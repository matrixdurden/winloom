# winloom WSL içinde derlenir, Windows'ta çalışır.
TARGET := target/x86_64-pc-windows-gnu

.PHONY: ui test build install

ui:
	cd ui && npm install && npm run dev

test:
	cd ui && npm run check
	cargo test --workspace

build:
	cd ui && npm install && npm run build
	cargo build --release
	@ls -lh $(TARGET)/release/winloom.exe $(TARGET)/release/WebView2Loader.dll

# Derler ve kullanıcının Programs klasörüne kurar; açık kopya kapatılıp yenisi açılır.
install: build
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$$(wslpath -w tools/install.ps1)" -From "$$(wslpath -w $(TARGET)/release)"
