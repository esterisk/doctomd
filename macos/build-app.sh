#!/bin/sh
# Compila tomd e crea dist/ToMd.app.
set -eu
cd "$(dirname "$0")/.."

cargo build --release
app=dist/ToMd.app
rm -rf "$app"
mkdir -p dist
osacompile -o "$app" macos/ToMd.applescript
cp target/release/tomd "$app/Contents/Resources/tomd"
# Aggiungere l'eseguibile invalida la firma: va rifatta.
codesign --force --deep --sign - "$app"
echo "Creata $app"
