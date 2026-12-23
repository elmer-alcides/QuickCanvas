<p align="center">
  <img src="assets/logo.png" alt="Logo de QuickCanvas" width="88" />
</p>

<h1 align="center">QuickCanvas</h1>

<p align="center">
  Lienzo infinito nativo, minimalista y de bajo consumo de memoria para diagramas rápidos, notas y bocetos.<br />
  <strong>~19 MB de RAM</strong> · <strong>Ejecutable portable de 5.9 MB</strong> · <strong>Sin dependencias externas</strong>
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>Español</strong>
</p>

---

## Vista previa

### Modo Oscuro — Arquitectura Low-RAM, Panel de Ajustes y Dock Bubble

![QuickCanvas Modo Oscuro](docs/screenshots/dark-mode.png)

### Modo Claro — Optimización de RAM/Binario, Menú Rápido (Clic Derecho) y Dock Completo

![QuickCanvas Modo Claro](docs/screenshots/light-mode.png)

---

## Instalación rápida

### Opción 1: Ejecutable portable (Windows)

1. Descarga o copia `QuickCanvas.exe` a cualquier carpeta local (por ejemplo, `C:\Users\<tu-usuario>\Apps\QuickCanvas.exe`).
2. Haz doble clic para abrirlo: no requiere instalador ni librerías adicionales.
3. Opcional: haz clic derecho en el ícono de la barra de tareas y elige **Anclar a la barra de tareas**.

Tus preferencias y dibujos se guardan automáticamente en `%APPDATA%\QuickCanvas\`.

### Opción 2: Compilar desde el código fuente

**Requisitos:** [Rust](https://rustup.rs/) (estable) y `rc.exe` (Windows SDK) o `llvm-rc` (para compilación cruzada desde Linux/WSL).

```bash
# Ejecutar pruebas unitarias
cargo test

# Compilar en Windows de forma nativa
cargo build --release

# Compilación cruzada para Windows desde Linux / WSL (requiere cargo-xwin + llvm-rc)
cargo xwin build --release --target x86_64-pc-windows-msvc
```

El binario optimizado se genera en `target/release/quickcanvas.exe` (o `target/x86_64-pc-windows-msvc/release/quickcanvas.exe`).

---

## Funcionalidades

| Área | Qué incluye |
| :--- | :--- |
| **Lienzo infinito** | Desplazamiento fluido, zoom centrado en el cursor (`25%`–`400%`), indicador de zoom efímero sin marco y 4 fondos (`Grid`, `Notebook`, `Dots`, `Blank`). |
| **Dibujo y vectores** | Bolígrafo, Marcador y Resaltador con suavizado EMA para mouse; Flecha, Rectángulo, Círculo y Línea (ajuste con `Shift`); Texto en línea (`T`); pegado de imágenes desde el portapapeles (`Ctrl+V`). |
| **Edición** | Selección por clic o marco, movimiento en grupo, redimensionamiento proporcional desde 4 esquinas, Borrador de objetos (`E`) y Deshacer/Rehacer (60 pasos). |
| **Temas adaptativos** | Pares de tinta de alto contraste que se adaptan automáticamente entre modo Claro y Oscuro, paleta personalizada `#HEX` y barra de título reactiva en Windows 11. |
| **Interfaz flexible** | Estilos de barra `Bubble` (predeterminado), `Full`, `Compact` y `Auto-hide`; posición `Top/Bottom/Left/Right`; menú rápido con clic derecho en el cursor; personalización directa de herramientas y Modo Foco (`Ctrl+H`). |
| **Persistencia** | Restaura tamaño, posición de ventana y preferencias (`config.toml`); autoguardado atómico del lienzo e imágenes PNG (`scene.json` + `media/`). |

---

## Arquitectura y decisiones técnicas

```text
src/
├── main.rs          # Punto de entrada, geometría de ventana e ícono embebido
├── app.rs           # Estado de la aplicación, docks, ajustes y atajos
├── theme.rs         # Paletas sRGB premezcladas (Claro/Oscuro) y tintas adaptativas
├── win_frame.rs     # Sincronización de barra de título y borde en Windows 11 (DWM)
├── config.rs        # Persistencia de preferencias y ventana (config.toml)
├── scene.rs         # Persistencia atómica de escena y caché LRU de imágenes
├── clipboard.rs     # Importación de imágenes RGBA del portapapeles (arboard)
├── canvas/mod.rs    # Renderizado infinito, frustum culling y cursores contextuales
├── domain/          # Lógica pura y testeable: cámara, suavizado y elementos vectoriales
└── ui/              # Íconos SVG Lucide embebidos e ícono procedural de la aplicación
```

| Decisión | Elección | Motivo |
| :--- | :--- | :--- |
| **Lenguaje e interfaz** | Rust + `iced` 0.13 | Arranque instantáneo, seguridad en memoria y estado predecible estilo Elm sin el consumo de Electron/WebView. |
| **Motor de renderizado** | `tiny-skia` (CPU) sobre `wgpu` | Elimina la sobrecarga en memoria del driver DX12, reduciendo la RAM **15 veces** (de `~287 MB` a `~19 MB`) y el tamaño del binario a la mitad (`5.9 MB`). |
| **Memoria en lienzos grandes** | Frustum culling + caché LRU | Los vectores fuera de pantalla no se dibujan; las imágenes pegadas se guardan en disco como PNG y solo se mantienen hasta 8 imágenes visibles decodificadas en RAM. |
| **Fidelidad de color** | Superficies sRGB opacas | Evita el aspecto lavado que produce el mezclado alfa en espacio lineal sobre paneles flotantes y bordes. |
| **Persistencia segura** | Escritura atómica con debounce | Guarda `scene.json` tras 500 ms de inactividad (y al cerrar) mediante archivo temporal y reemplazo atómico para evitar corrupción. |
| **Integración con Windows** | `build.rs` + `dwmapi.dll` | Incrusta un `.ico` multiresolución (`16`–`256 px`) en el ejecutable y sincroniza la barra de título nativa con el tema activo. |

---

## Atajos de teclado

| Atajo | Acción |
| :--- | :--- |
| `V` / `P` / `M` / `H` / `E` | Seleccionar / Bolígrafo / Marcador / Resaltador / Borrador |
| `A` / `R` / `O` / `L` / `T` | Flecha / Rectángulo / Círculo / Línea / Texto |
| `Espacio` + Arrastrar / Clic central | Mover el lienzo |
| `Ctrl` + Rueda / `Ctrl` + `0` | Zoom en el cursor / Restablecer zoom al 100% |
| `Clic derecho` | Abrir menú rápido en el cursor |
| `Ctrl+V` | Pegar imagen desde el portapapeles |
| `Ctrl+Z` / `Ctrl+Y` | Deshacer / Rehacer |
| `Ctrl+H` / `Esc` | Activar Modo Foco / Salir de Modo Foco o cancelar |
| `Supr` / `Retroceso` | Eliminar elementos seleccionados |
