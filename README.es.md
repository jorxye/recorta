# Recorta

[English](README.md) · **Español**

Un recortador de video pequeño y portable para Windows con interfaz liquid glass. Cortar, encuadrar, hacer zoom y exportar. Nada más.

### [⬇ Descargar Recorta.exe](https://github.com/jorxye/recorta/releases/latest/download/Recorta.exe)

Un solo archivo, unos 36 MB, con FFmpeg incluido. Sin instalador, funciona sin internet y nunca toca tu original.

![Recorta recortando un video en formato 9:16](docs/screenshot-es.png)

## Funciones

- **Cortar en el tiempo** con tiradores sobre miniaturas, o escribiendo los tiempos
- **Recortar el encuadre:** libre, 16:9, 9:16 o 1:1
- **Zoom** a una zona, ampliada a la resolución original
- **Vista previa en vivo** del resultado antes de exportar
- **Sin pérdida** si solo cortas; recodificación en alta calidad en los demás casos
- Exportación **Turbo GPU** con NVIDIA, Intel o AMD cuando está disponible
- Abre casi todo: los formatos que el visor no muestra reciben una vista previa temporal
- Inglés y español

## Uso

1. Arrastra un video a la ventana.
2. Mueve los dos tiradores.
3. Si quieres, elige **Recortar** o **Zoom** y arrastra el recuadro (la rueda lo agranda o achica).
4. **Exportar**.

| Tecla | Acción |
| --- | --- |
| `Espacio` | Reproducir / pausa |
| `I` / `O` | Marcar inicio / fin |
| `←` `→` | Avanzar un fotograma (`Shift`: un segundo) |

## Sobre la calidad

| Qué haces | Qué pasa |
| --- | --- |
| Solo cortar | Se copian los flujos: sin pérdida. El inicio salta al fotograma clave anterior. |
| Corte exacto, recorte o zoom | Se recodifica con x264 CRF 17: se ve casi idéntico, pero no es igual bit a bit. |
| Turbo GPU | Mucho más rápido, archivos algo mayores. Las fuentes de 10 bits usan siempre la CPU. |

## Requisitos

Windows 10 u 11 (x64) con [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), que Windows 11 ya incluye.

El archivo no está firmado, así que SmartScreen puede avisar: **Más información → Ejecutar de todas formas**. La primera vez descomprime el motor de video en `%LOCALAPPDATA%\Recorta`.

## Compilar

Necesitas [Rust](https://rustup.rs) y las Visual C++ Build Tools.

```powershell
./scripts/fetch-ffmpeg.ps1
```

```powershell
cargo build --release
```

Pruebas: `cargo test -- --include-ignored`. Si la ruta de tu carpeta es muy larga, define `CARGO_TARGET_DIR` con una corta.

## Licencia

[GPL-3.0-or-later](LICENSE). Incluye [FFmpeg](https://ffmpeg.org) (GPLv3), compilación "essentials" de [gyan.dev](https://www.gyan.dev/ffmpeg/builds/); código fuente en [ffmpeg.org](https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz).
