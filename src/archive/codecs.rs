//! Índice e leitura seletiva sem extrair o conteúdo para o disco.
use super::{Archive, ArchiveFormat, ArchiveFormat::*, Member, archive_stem};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

const LIMIT_KIB: usize = 256 * 1024;
type Check<'a> = &'a dyn Fn() -> io::Result<()>;

fn rar_options() -> rars::ArchiveReadOptions<'static> {
    rars::ArchiveReadOptions::new()
        .with_max_reader_workspace_bytes((LIMIT_KIB * 1024) as u64)
        .with_max_rar50_dictionary_bytes((LIMIT_KIB * 1024) as u64)
        .with_strict_member_sizes(true)
}

fn rar(path: &Path) -> io::Result<rars::Archive> {
    rars::ArchiveReader::read_path_with_options(path, rar_options()).map_err(io::Error::other)
}

fn seven(path: &Path) -> io::Result<sevenz_rust2::ArchiveReader<File>> {
    sevenz_rust2::ArchiveReader::new_with_memory_limit(File::open(path)?, sevenz_rust2::Password::empty(), LIMIT_KIB)
        .map_err(io::Error::other)
}

// O TAR também lê dados ao avançar sobre membros não selecionados.
struct Checked<'a> {
    reader: Box<dyn Read>,
    check: Check<'a>,
}

impl Read for Checked<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (self.check)()?;
        self.reader.read(buf)
    }
}

fn stream<'a>(path: &Path, format: ArchiveFormat, check: Check<'a>) -> io::Result<Checked<'a>> {
    let file = BufReader::new(File::open(path)?);
    let reader: Box<dyn Read> = match format {
        Tar => Box::new(file),
        Gzip | TarGz => Box::new(flate2::bufread::MultiGzDecoder::new(file)),
        TarBz2 => Box::new(bzip2::bufread::MultiBzDecoder::new(file)),
        TarXz => Box::new(lzma_rust2::XzReader::new_mem_limit(file, true, LIMIT_KIB as u32)),
        _ => return Err(io::Error::other("Formato de fluxo inválido")),
    };
    Ok(Checked { reader, check })
}

pub(super) fn list(path: &Path, format: ArchiveFormat, check: Check<'_>, mut add: impl FnMut(String, Member)) -> io::Result<()> {
    match format {
        Zip => {
            let mut zip = zip::ZipArchive::new(File::open(path)?)?;
            for index in 0..zip.len() {
                check()?;
                let e = zip.by_index_raw(index)?;
                let modified = e.last_modified().and_then(|d| {
                    chrono::NaiveDate::from_ymd_opt(d.year().into(), d.month().into(), d.day().into())?
                        .and_hms_opt(d.hour().into(), d.minute().into(), d.second().into())?
                        .and_local_timezone(chrono::Local).earliest().map(Into::into)
                });
                add(e.name()?.into_owned(), Member {
                    index, is_dir: e.is_dir(), is_link: e.is_symlink(), size: e.size(), modified,
                    mode: e.unix_mode().unwrap_or(0) & 0o777,
                });
            }
        }
        Rar => {
            for (index, entry) in rar(path)?.members().enumerate() {
                check()?;
                let m = entry.meta;
                if m.is_split_after || m.is_split_before {
                    return Err(io::Error::other("RAR dividido em volumes não suportado"));
                }
                add(m.name_lossy(), Member {
                    index, is_dir: m.is_directory, size: m.unpacked_size,
                    is_link: m.is_redirection || m.file_attr & 0o170000 == 0o120000,
                    modified: m.modification_time().and_then(|t| t.try_into().ok()), mode: 0,
                });
            }
        }
        SevenZip => {
            for (index, e) in seven(path)?.archive().files.iter().enumerate() {
                check()?;
                if e.is_anti_item { continue; }
                let mode = e.windows_attributes >> 16;
                add(e.name.clone(), Member {
                    index, is_dir: e.is_directory, size: e.size, mode: mode & 0o777,
                    is_link: mode & 0o170000 == 0o120000 || e.windows_attributes & 0x400 != 0,
                    modified: e.has_last_modified_date.then(|| e.last_modified_date.into()),
                });
            }
        }
        Gzip => {
            let size = io::copy(&mut stream(path, format, check)?, &mut io::sink())?;
            // Não usar o nome opcional recebido no cabeçalho GZIP como destino.
            let name = archive_stem(&path.file_name().unwrap_or_default().to_string_lossy());
            add(name, Member { size, ..Default::default() });
        }
        Tar | TarGz | TarBz2 | TarXz => {
            let mut tar = tar::Archive::new(stream(path, format, check)?);
            for (index, entry) in tar.entries()?.enumerate() {
                let entry = entry?;
                let h = entry.header();
                let kind = h.entry_type();
                add(entry.path()?.to_string_lossy().into_owned(), Member {
                    index, is_dir: kind.is_dir(), size: entry.size(), mode: h.mode().unwrap_or(0) & 0o777,
                    is_link: !(kind.is_dir() || kind.is_file() || kind.is_gnu_sparse()),
                    modified: h.mtime().ok().and_then(|s| UNIX_EPOCH.checked_add(Duration::from_secs(s))),
                });
            }
            // Lê o rodapé do compressor e valida o checksum antes de extrair.
            io::copy(&mut tar.into_inner(), &mut io::sink())?;
        }
    }
    Ok(())
}

impl Archive {
    /// Uma única passagem para todo o lote, inclusive em TAR comprimido e blocos 7Z sólidos.
    pub fn visit(&self, mut wanted: BTreeSet<usize>, check: Check<'_>, mut read: impl FnMut(usize, &mut dyn Read) -> io::Result<()>) -> io::Result<()> {
        if wanted.is_empty() { return Ok(()); }
        if self.is_stale() { return Err(io::Error::other("Arquivo alterado. Atualize o painel.")); }
        match self.format {
            Zip => {
                let mut zip = zip::ZipArchive::new(File::open(&self.file)?)?;
                for i in wanted {
                    check()?;
                    read(i, &mut zip.by_index(i)?)?;
                }
            }
            Rar => {
                let rar = rar(&self.file)?;
                for i in wanted {
                    check()?;
                    let mut member = rar.open_member(i, rar_options()).map_err(io::Error::other)?;
                    read(i, &mut member)?;
                }
            }
            SevenZip => {
                let mut source = File::open(&self.file)?;
                let password = sevenz_rust2::Password::empty();
                let arc = sevenz_rust2::Archive::read_with_memory_limit(&mut source, &password, LIMIT_KIB).map_err(io::Error::other)?;
                let mut blocks = BTreeSet::new();
                for &i in &wanted {
                    check()?;
                    match arc.stream_map.file_block_index.get(i) {
                        Some(Some(block)) => { blocks.insert(*block); }
                        Some(None) => read(i, &mut io::empty())?,
                        None => return Err(io::Error::other("Índice 7Z inválido")),
                    }
                }
                for block in blocks {
                    let decoder = sevenz_rust2::BlockDecoder::new_with_memory_limit(1, LIMIT_KIB, block, &arc, &password, &mut source);
                    let mut i = arc.stream_map.block_first_file_index[block];
                    let last = i + decoder.entry_count();
                    decoder.for_each_entries(&mut |_, input| {
                        check()?;
                        if wanted.contains(&i) { read(i, input)?; }
                        i += 1;
                        Ok(wanted.range(i..last).next().is_some())
                    }).map_err(io::Error::other)?;
                }
            }
            Gzip => read(0, &mut stream(&self.file, Gzip, check)?)?,
            Tar | TarGz | TarBz2 | TarXz => {
                let mut tar = tar::Archive::new(stream(&self.file, self.format, check)?);
                for (i, e) in tar.entries()?.enumerate() {
                    let mut entry = e?;
                    if wanted.remove(&i) { read(i, &mut entry)?; }
                    if wanted.is_empty() { break; }
                }
                if !wanted.is_empty() { return Err(io::Error::other("TAR incompleto")); }
            }
        }
        Ok(())
    }

    pub fn read_head(&self, inner: &str, max: u64) -> Result<Vec<u8>, String> {
        self.read_head_checked(inner, max, &|| Ok(()))
    }

    pub fn read_head_checked(&self, inner: &str, max: u64, check: Check<'_>) -> Result<Vec<u8>, String> {
        let m = self.members.get(inner).ok_or("Item não encontrado no arquivo compactado")?;
        if m.is_dir || m.is_link { return Err("Pastas e links não podem ser lidos".into()); }
        let mut data = Vec::new();
        self.visit([m.index].into(), check, |_, input| {
            let mut buf = vec![0; 64 * 1024];
            let mut reader = input.take(max);
            loop {
                check()?;
                let n = reader.read(&mut buf)?;
                if n == 0 { break; }
                data.extend_from_slice(&buf[..n]);
            }
            Ok(())
        }).map_err(|e| e.to_string())?;
        Ok(data)
    }
}
