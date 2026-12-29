//! Escrita por fluxo. Só removemos o destino em caso de erro se nós o criamos.
use super::{ArchiveFormat, Worker, zip_name};
use flate2::{Compression, write::GzEncoder};
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

struct Source<'a> {
    file: File,
    worker: &'a Worker,
}

impl Read for Source<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.worker.checkpoint()?;
        let n = self.file.read(buf)?;
        if n != 0 {
            let mut p = self.worker.progress.lock().unwrap();
            p.done_bytes += n as u64;
            p.file_done += n as u64;
            self.worker.ctx.request_repaint();
        }
        Ok(n)
    }
}

fn walk(w: &Worker, sources: &[PathBuf], base: &Path, archive: &Path,
        mut append: impl FnMut(&Path, &Path, &fs::Metadata, Option<Source<'_>>) -> io::Result<()>) -> io::Result<()> {
    let mut stack: Vec<_> = sources.iter().rev().cloned().collect();
    let output = archive.canonicalize()?;
    while let Some(path) = stack.pop() {
        w.checkpoint()?;
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_file() && path.canonicalize()? == output { continue; }
        let rel = path.strip_prefix(base).map_err(io::Error::other)?;
        let input = if meta.is_file() {
            let file = File::open(&path)?;
            let mut p = w.progress.lock().unwrap();
            p.current = path.display().to_string();
            p.file_total = meta.len();
            p.file_done = 0;
            Some(Source { file, worker: w })
        } else if meta.is_dir() || meta.is_symlink() {
            None
        } else {
            return Err(io::Error::other(format!("Arquivo especial: {}", path.display())));
        };
        append(&path, rel, &meta, input)?;
        if meta.is_dir() {
            let mut children = vec![];
            for entry in fs::read_dir(&path)? {
                w.checkpoint()?;
                children.push(entry?.path());
            }
            children.sort();
            stack.extend(children.into_iter().rev());
        } else {
            w.progress.lock().unwrap().done_files += 1;
        }
    }
    Ok(())
}

fn tar<W: Write>(w: &Worker, sources: &[PathBuf], base: &Path, archive: &Path, output: W) -> io::Result<W> {
    let mut builder = tar::Builder::new(output);
    builder.follow_symlinks(false);
    walk(w, sources, base, archive, |path, rel, meta, input| {
        if let Some(mut input) = input {
            let mut header = tar::Header::new_gnu();
            header.set_metadata(meta);
            builder.append_data(&mut header, rel, (&mut input).take(meta.len()))?;
            if input.file.metadata()?.len() != meta.len() {
                return Err(io::Error::other(format!("Arquivo alterado: {}", path.display())));
            }
            Ok(())
        } else {
            builder.append_path_with_name(path, rel)
        }
    })?;
    builder.into_inner()
}

fn encode(w: &Worker, sources: &[PathBuf], base: &Path, archive: &Path, format: ArchiveFormat, file: File) -> io::Result<()> {
    use ArchiveFormat::*;
    let output = BufWriter::new(file);
    match format {
        Zip => {
            let mut writer = zip::ZipWriter::new(output);
            walk(w, sources, base, archive, |path, rel, meta, input| {
                let name = zip_name(rel);
                let opts = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .large_file(meta.len() > u32::MAX as u64);
                #[cfg(unix)]
                let opts = opts.unix_permissions(std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777);
                if let Some(mut input) = input {
                    writer.start_file(name, opts)?;
                    if !w.pump(&mut input.file, &mut writer, path).map_err(io::Error::other)? {
                        writer.abort_file()?;
                    }
                } else if meta.is_symlink() {
                    writer.add_symlink(name, fs::read_link(path)?.to_string_lossy(), opts)?;
                } else {
                    writer.add_directory(format!("{name}/"), opts)?;
                }
                Ok(())
            })?;
            writer.finish()?.flush()
        }
        Tar => tar(w, sources, base, archive, output)?.flush(),
        TarGz => tar(w, sources, base, archive, GzEncoder::new(output, Compression::default()))?.finish()?.flush(),
        TarBz2 => {
            let bz = bzip2::write::BzEncoder::new(output, bzip2::Compression::default());
            tar(w, sources, base, archive, bz)?.finish()?.flush()
        }
        TarXz => {
            let xz = lzma_rust2::XzWriter::new(output, lzma_rust2::XzOptions::with_preset(3))?;
            tar(w, sources, base, archive, xz)?.finish()?.flush()
        }
        Gzip => {
            let mut gz = GzEncoder::new(output, Compression::default());
            walk(w, sources, base, archive, |_, _, _, input| {
                let mut input = input.ok_or_else(|| io::Error::other("GZIP aceita apenas um arquivo regular"))?;
                io::copy(&mut input, &mut gz)?;
                Ok(())
            })?;
            gz.finish()?.flush()
        }
        SevenZip => {
            let mut writer = sevenz_rust2::ArchiveWriter::new(output).map_err(io::Error::other)?;
            walk(w, sources, base, archive, |path, rel, meta, input| {
                if meta.is_symlink() {
                    return Err(io::Error::other(format!("7Z: link não suportado: {}", path.display())));
                }
                let entry = sevenz_rust2::ArchiveEntry::from_path(path, zip_name(rel));
                writer.push_archive_entry(entry, input).map_err(io::Error::other)?;
                Ok(())
            })?;
            writer.finish()?.flush()
        }
        _ => Err(io::Error::other("Formato de saída não suportado")),
    }
}

pub(super) fn write(w: &Worker, sources: &[PathBuf], base: &Path, archive: &Path, format: ArchiveFormat) -> Result<(), String> {
    if sources.is_empty() { return Err("Selecione arquivos para compactar".into()); }
    if format == ArchiveFormat::Gzip && (sources.len() != 1 || !sources[0].is_file()) {
        return Err("GZIP aceita um arquivo. Para pastas, use TAR.GZ.".into());
    }
    w.checkpoint().map_err(|e| e.to_string())?;
    let file = File::create_new(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    let result = encode(w, sources, base, archive, format, file).map_err(|e| format!("{}: {e}", archive.display()));
    if result.is_err() || w.cancelled() {
        let _ = fs::remove_file(archive);
    }
    result
}
