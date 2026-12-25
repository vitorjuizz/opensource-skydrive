#!/usr/bin/env bash
# Builds the installer on Linux. Needs cargo with the x86_64-pc-windows-gnu target,
# cmake, mingw-w64 (posix) and nsis. Use: montar.sh <output folder>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(mkdir -p "$1" && cd "$1" && pwd)
commit=306c88f4d1286aec1bf96e544632897886af5501
engine=$out/whisper.cpp
host=x86_64-w64-mingw32

if [ ! -d "$engine" ]; then
  git -c advice.detachedHead=false clone -q --depth 1 -b v1.9.2 https://github.com/ggml-org/whisper.cpp "$engine"
fi
test "$(git -C "$engine" rev-parse HEAD)" = "$commit"
python3 "$here/preferir.py" "$engine"
# GCC does not align the stack for AVX on Windows, so moves must accept any address.
moves=-Wa,-muse-unaligned-vector-move
cmake -S "$engine" -B "$out/engine" -DCMAKE_SYSTEM_NAME=Windows -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
  -DCMAKE_C_COMPILER=$host-gcc-posix -DCMAKE_CXX_COMPILER=$host-g++-posix -DCMAKE_RC_COMPILER=$host-windres \
  -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON -DGGML_BACKEND_DL=ON -DGGML_NATIVE=OFF -DGGML_CPU_ALL_VARIANTS=ON \
  -DGGML_OPENMP=OFF -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_SERVER=OFF \
  "-DCMAKE_C_FLAGS=-include $here/mingw.h -DWIN32_LEAN_AND_MEAN $moves" "-DCMAKE_CXX_FLAGS=$moves" \
  "-DCMAKE_CXX_STANDARD_LIBRARIES=-ladvapi32 -lkernel32 -luser32" > "$out/cmake.log"
cmake --build "$out/engine" -j"$(nproc)" > "$out/engine.log" 2>&1 || { grep -m5 -i error "$out/engine.log"; exit 1; }

$host-g++-posix -O2 -std=c++17 -mconsole -I"$engine/include" -I"$engine/ggml/include" "$here/ouvido.cpp" -o "$out/engine/bin/ouvido.exe" \
  $(find "$out/engine" -name 'libwhisper.dll.a' -o -name 'libparakeet.dll.a' -o -name 'libggml.dll.a' -o -name 'ggml.dll.a' -o -name 'ggml-base.dll.a' -o -name 'libggml-base.dll.a')

cd "$here/.."
cargo build --release --locked --target x86_64-pc-windows-gnu --bins --examples
built=${CARGO_TARGET_DIR:-target}/x86_64-pc-windows-gnu/release

files=$out/arquivos
rm -rf "$files" && mkdir -p "$files/voz" "$out/testes/examples"
cp "$built/assistente.exe" "$files/"
cp "$built/examples/claude_falso.exe" "$out/testes/examples/"
cp "$out"/engine/bin/{ouvido.exe,libwhisper.dll,libparakeet.dll,ggml.dll,ggml-base.dll} "$out"/engine/bin/ggml-cpu-*.dll "$files/voz/"
for name in libstdc++-6.dll libgcc_s_seh-1.dll libwinpthread-1.dll; do
  cp "$($host-g++-posix -print-file-name=$name)" "$files/voz/"
done
$host-strip "$files"/voz/*
python3 "$here/licencas.py" "$engine" > "$files/LICENCAS.txt"
cp "$here/LEIA-ME.txt" "$files/"
cp -r "$here/../extensao" "$files/"
makensis -V2 -INPUTCHARSET UTF8 "-DFILES=$files" "-DOUT=$out/Assistente-OSSK-Instalador.exe" "$here/instalador.nsi"
sha256sum "$out/Assistente-OSSK-Instalador.exe"
