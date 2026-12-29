#!/usr/bin/env bash
# Constrói o aplicativo nativo macOS ("Midnight Rust Commander.app") e gera o
# instalador "Midnight Rust Commander.pkg" pronto para instalar em /Applications.

set -euo pipefail

# IDEs e shells não interativos nem sempre carregam o PATH do rustup
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
    echo "Erro: 'cargo' não encontrado. Instale o Rust em https://rustup.rs/" >&2
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

APP_NAME="Midnight Rust Commander"
BIN_NAME="midnight-rust-commander"
BUNDLE_ID="io.midnightrustcommander.app"
VERSION="$(awk -F'"' '/^version *= *"/ { print $2; exit }' "$APP_ROOT/Cargo.toml")"
OUT_PKG="${1:-$APP_ROOT/Midnight Rust Commander.pkg}"
ARCH=${2:-$(uname -m)}
case "$ARCH" in
    arm64) TARGET=aarch64-apple-darwin ;;
    x86_64) TARGET=x86_64-apple-darwin ;;
    *) echo "Arquitetura não suportada: $ARCH" >&2; exit 1 ;;
esac

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/mrc-pkg.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

echo "==> [1/5] Compilando binário otimizado (release)..."
(cd "$APP_ROOT" && cargo build --release --locked)
HOST_BIN="$APP_ROOT/target/release/$BIN_NAME"
RELEASE_BIN="$HOST_BIN"
if [[ $ARCH != "$(uname -m)" ]]; then
    (cd "$APP_ROOT" && cargo build --release --locked --target "$TARGET")
    RELEASE_BIN="$APP_ROOT/target/$TARGET/release/$BIN_NAME"
fi
lipo "$RELEASE_BIN" -verify_arch "$ARCH"

echo "==> [2/5] Gerando ícone AppIcon.icns em alta resolução..."
MASTER_PNG="$STAGE/icon-1024.png"
"$HOST_BIN" --export-icon "$MASTER_PNG"

ICONSET="$STAGE/AppIcon.iconset"
mkdir -p "$ICONSET"
for sz in 16 32 128 256 512; do
    sips -z "$sz" "$sz" "$MASTER_PNG" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    sips -z "$sz2" "$sz2" "$MASTER_PNG" --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null
done
ICNS_FILE="$STAGE/AppIcon.icns"
iconutil -c icns "$ICONSET" -o "$ICNS_FILE"

echo "==> [3/5] Montando pacote '$APP_NAME.app'..."
PAYLOAD_DIR="$STAGE/payload"
APP_BUNDLE="$PAYLOAD_DIR/$APP_NAME.app"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"

cp "$RELEASE_BIN" "$APP_BUNDLE/Contents/MacOS/$BIN_NAME"
chmod 755 "$APP_BUNDLE/Contents/MacOS/$BIN_NAME"
bash "$SCRIPT_DIR/../7zip.sh" "mac-$ARCH" "$STAGE/7zip"
install -m 755 "$STAGE/7zip/7zz" "$APP_BUNDLE/Contents/MacOS/7zz"
cp "$STAGE/7zip/7zip-license.txt" "$APP_BUNDLE/Contents/Resources/"
codesign --force --sign - "$APP_BUNDLE/Contents/MacOS/7zz"
cp "$ICNS_FILE" "$APP_BUNDLE/Contents/Resources/AppIcon.icns"
printf 'APPL????' > "$APP_BUNDLE/Contents/PkgInfo"

cat > "$APP_BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>pt-BR</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>${BIN_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.utilities</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
EOF

# Assinatura ad-hoc obrigatória no macOS Apple Silicon para execução limpa
codesign --force --deep --sign - "$APP_BUNDLE"
codesign --verify --verbose=2 "$APP_BUNDLE"

echo "==> [4/5] Criando pacote de componente macOS..."
COMP_PLIST="$STAGE/component.plist"
pkgbuild --analyze --root "$PAYLOAD_DIR" "$COMP_PLIST" >/dev/null
plutil -replace 0.BundleIsRelocatable -bool NO "$COMP_PLIST"

COMP_PKG="$STAGE/component.pkg"
pkgbuild \
    --root "$PAYLOAD_DIR" \
    --component-plist "$COMP_PLIST" \
    --scripts "$SCRIPT_DIR/scripts" \
    --install-location "/Applications" \
    --identifier "$BUNDLE_ID" \
    --version "$VERSION" \
    "$COMP_PKG" >/dev/null

echo "==> [5/5] Gerando instalador final '$OUT_PKG'..."
RES_DIR="$STAGE/resources"
mkdir -p "$RES_DIR"

cat > "$RES_DIR/welcome.html" <<EOF
<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<style>
  :root { color-scheme: light dark; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "Helvetica Neue", sans-serif;
    font-size: 13px;
    line-height: 1.55;
    margin: 12px 8px;
  }
  h1 { font-size: 20px; margin-bottom: 8px; }
  ul { padding-left: 20px; }
  li { margin-bottom: 4px; }
</style>
</head>
<body>
  <h1>Bem-vindo ao ${APP_NAME}</h1>
  <p>Este assistente instalará o <strong>${APP_NAME} ${VERSION}</strong> na pasta <strong>Aplicativos</strong> do seu Mac.</p>
  <ul>
    <li>Gerenciador de arquivos rápido de dois painéis escrito em Rust.</li>
    <li>Três visuais integrados: Nativo escuro, Moderno e Clássico.</li>
    <li>Cópia e movimentação arrastando entre painéis, compactação ZIP/TAR.GZ, busca, comparação de pastas e editor integrado.</li>
  </ul>
  <p>Clique em <strong>Continuar</strong> para prosseguir com a instalação.</p>
</body>
</html>
EOF

cat > "$RES_DIR/conclusion.html" <<EOF
<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<style>
  :root { color-scheme: light dark; }
  body {
    font-family: -apple-system, BlinkMacSystemFont, "Helvetica Neue", sans-serif;
    font-size: 13px;
    line-height: 1.55;
    margin: 12px 8px;
  }
  h1 { font-size: 20px; margin-bottom: 8px; }
</style>
</head>
<body>
  <h1>Instalação concluída</h1>
  <p>O <strong>${APP_NAME}</strong> foi instalado em <strong>/Applications/${APP_NAME}.app</strong>.</p>
  <p>Você já pode abri-lo pelo Launchpad, Spotlight ou diretamente na pasta Aplicativos.</p>
  <p>No Terminal, execute <code>${BIN_NAME}</code>. O instalador preserva comandos existentes em <code>/usr/local/bin</code>.</p>
</body>
</html>
EOF

DIST_XML="$STAGE/distribution.xml"
cat > "$DIST_XML" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
    <title>${APP_NAME}</title>
    <organization>${BUNDLE_ID}</organization>
    <domains enable_anyone="true" enable_currentUserHome="false" enable_localSystem="true"/>
    <options customize="never" require-scripts="false" hostArchitectures="$ARCH"/>
    <welcome file="welcome.html" mime-type="text/html"/>
    <conclusion file="conclusion.html" mime-type="text/html"/>
    <choices-outline>
        <line choice="default">
            <line choice="${BUNDLE_ID}"/>
        </line>
    </choices-outline>
    <choice id="default"/>
    <choice id="${BUNDLE_ID}" visible="false">
        <pkg-ref id="${BUNDLE_ID}"/>
    </choice>
    <pkg-ref id="${BUNDLE_ID}" version="${VERSION}" onConclusion="none">component.pkg</pkg-ref>
</installer-gui-script>
EOF

mkdir -p "$(dirname "$OUT_PKG")"
rm -f "$OUT_PKG"
productbuild \
    --distribution "$DIST_XML" \
    --resources "$RES_DIR" \
    --package-path "$STAGE" \
    "$OUT_PKG" >/dev/null

echo "==> Instalador criado com sucesso em: $OUT_PKG"
