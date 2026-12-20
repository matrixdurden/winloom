# winloom WSL içinde derlenir, Windows'ta çalışır.
TARGET := target/x86_64-pc-windows-gnu
VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
DIST := dist
# Güncelleyici (app/src/update.rs) ve install.ps1 bu adları bekler.
PACKAGE := winloom-windows-x64.zip

.PHONY: ui test build install package release

ui:
	cd ui && npm install && npm run dev

test:
	cd ui && npm run check
	cargo build
	@# Uygulamanın test ikilisi WebView2Loader.dll yanında olmadan açılmaz.
	cp $(TARGET)/debug/WebView2Loader.dll $(TARGET)/debug/deps/
	cargo test --workspace

build:
	cd ui && npm install && npm run build
	cargo build --release
	@ls -lh $(TARGET)/release/winloom.exe $(TARGET)/release/WebView2Loader.dll

# Derler ve kullanıcının Programs klasörüne kurar; açık kopya kapatılıp yenisi açılır.
# Tek satırlık kurulumun betiği: indirmek yerine bu derlemeyi alır.
install: build
	cd $(TARGET)/release && WINLOOM_FROM="$$(wslpath -w .)" WSLENV=WINLOOM_FROM powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "iex (Get-Content -Raw -Encoding UTF8 '$$(wslpath -w $(CURDIR)/install.ps1)')"

# Yayın dosyaları: paket ve SHA256SUMS.
package: build
	mkdir -p $(DIST)
	python3 -c 'import sys,zipfile; z=zipfile.ZipFile(sys.argv[1],"w",zipfile.ZIP_DEFLATED,compresslevel=9); [z.write(f"$(TARGET)/release/{n}",n) for n in ("winloom.exe","WebView2Loader.dll")]; z.close()' $(DIST)/$(PACKAGE)
	cd $(DIST) && sha256sum $(PACKAGE) > SHA256SUMS && cat SHA256SUMS

# GitHub'da v$(VERSION) yayınını açar; notlar docs/notes/$(VERSION).md'den.
release: test package
	@test -f docs/notes/$(VERSION).md || (echo "docs/notes/$(VERSION).md yok" && false)
	@git diff --quiet HEAD || (echo "commit edilmemiş değişiklik var" && false)
	git push origin main
	gh release create v$(VERSION) $(DIST)/$(PACKAGE) $(DIST)/SHA256SUMS --title "winloom $(VERSION)" --notes-file docs/notes/$(VERSION).md --target main
