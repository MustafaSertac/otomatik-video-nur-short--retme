# Stüdyo imajı. Depo kökünden derlenir: docker build -f self-hosted/Dockerfile .
# Taban imajlar ve FFmpeg özetle sabittir; yükseltme elle yapılır.

FROM rust:1-slim-trixie@sha256:80ef3a39857119e38e07dec5b547e64e0834a0454a94786fd3b4addf82d18f97 AS sunucu
WORKDIR /kaynak
COPY Cargo.toml Cargo.lock ./
COPY tools tools
COPY server server
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/kaynak/target \
    cargo build --release --locked -p video-ekibi --config profile.release.debug=false --config profile.release.strip=true \
    && cp target/release/video-ekibi /video-ekibi

FROM node:24-trixie-slim@sha256:fc3d17e5f2086c620cceb5410af6a7b1e44e6e3079865fbd991101784c896fe6 AS panel
WORKDIR /panel
ENV NEXT_TELEMETRY_DISABLED=1
COPY frontend/package.json frontend/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-fund --no-audit
COPY frontend ./
# Çizim parçalarını ayıran araç TypeScript'i çalışırken de kullanır; derlemeden sonra yalnız o kalır.
RUN --mount=type=cache,target=/panel/.next/cache npm run build \
    && mv node_modules/typescript /typescript && npm prune --omit=dev --no-fund --no-audit && mv /typescript node_modules/typescript

# Windows'ta kullanılan paketin Linux sürümü (imageio-ffmpeg, BSD-2; içindeki FFmpeg GPL).
FROM node:24-trixie-slim@sha256:fc3d17e5f2086c620cceb5410af6a7b1e44e6e3079865fbd991101784c896fe6 AS ffmpeg
RUN apt-get update && apt-get install -y --no-install-recommends unzip
ADD --checksum=sha256:4749aa8d7c46c0c194373e97d0dba0b8cee66cd1c4fcea84a91ac37d46f79dc1 \
    https://files.pythonhosted.org/packages/5d/14/3b70aad546d18016d41ab45f41046ea0ab857a9b353fdf12f3f07a7a6f15/imageio_ffmpeg-0.8.2-py3-none-manylinux_2_28_x86_64.whl /paket.zip
RUN unzip -q /paket.zip -d /paket && install -m 755 /paket/imageio_ffmpeg/binaries/ffmpeg-* /ffmpeg && /ffmpeg -version

FROM node:24-trixie-slim@sha256:fc3d17e5f2086c620cceb5410af6a7b1e44e6e3079865fbd991101784c896fe6
LABEL org.opencontainers.image.source=https://github.com/MustafaSertac/otomatik-video-nur-short--retme
# git ve npm stil kütüphanesini, curl Claude CLI'yi kurar; lib* paketleri çizim tarayıcısı içindir.
RUN --mount=type=cache,target=/var/lib/apt/lists --mount=type=cache,target=/var/cache/apt \
    apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl git procps fontconfig fonts-noto-core fonts-noto-color-emoji \
        libasound2t64 libatk-bridge2.0-0t64 libatk1.0-0t64 libatspi2.0-0t64 libcairo2 libcups2t64 libdbus-1-3 libdrm2 libgbm1 \
        libglib2.0-0t64 libnspr4 libnss3 libpango-1.0-0 libx11-6 libxcb1 libxcomposite1 libxdamage1 libxext6 libxfixes3 libxkbcommon0 libxrandr2
COPY self-hosted/yazitipleri.conf /etc/fonts/local.conf
COPY --from=ffmpeg /ffmpeg /usr/local/bin/ffmpeg
COPY --from=sunucu /video-ekibi /usr/local/bin/video-ekibi
COPY --chmod=755 self-hosted/claude-baglan /usr/local/bin/claude-baglan
WORKDIR /uygulama
COPY .env.example ./
COPY seed seed
COPY server/kits server/kits
COPY --from=panel /panel frontend
# Depoya kaydedilen projeler de kalıcı birimde durur.
RUN ln -s /veri/projeler seed/projeler \
    && mkdir -p /veri/ev /veri/projeler /parola /sesler/gecici /sesler/minio /arsiv && chown -R node:node /veri /parola /sesler
ENV STUDIO_NO_GPU=1 STUDIO_ROOT=/uygulama STUDIO_ENV=/veri/.env STUDIO_SECRETS=/parola \
    VIDEO_DATA_DIR=/veri/studio STYLE_LIBRARY_DIR=/veri/lemo-opuscar MINIO_DATA_DIR=/sesler/minio \
    VIDEO_FFMPEG=/usr/local/bin/ffmpeg VIDEO_FONT="Noto Sans" VIDEO_QUOTE_FONT="Noto Serif" \
    HOME=/veri/ev NPM_CONFIG_PREFIX=/veri/ev/.local PATH=/veri/ev/.local/bin:/usr/local/bin:/usr/bin:/bin
USER node
EXPOSE 3000
# Ctrl+C ile aynı düzenli kapanış: süren işler durdurulur, sonra Sürdür ile devam eder.
STOPSIGNAL SIGINT
CMD ["video-ekibi", "--docker"]
