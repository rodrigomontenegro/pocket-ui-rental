# Pocket UI Rental · Videoclub

[English](#english) · [Build and test](#build-and-test)

Versión experimental de la comunidad para **Pocket UI 1.0.2 ya instalado**. Primero probamos el perfil
Anbernic RG34XXSP de ROCKNIX a 720 × 480 en simulación. Falta probar la instalación, los botones, el
lanzamiento de juegos, las partidas y la suspensión en una consola real con cada sistema.

El videoclub funciona sin internet. Para descargar imágenes de ScreenScraper podés
[configurar tus credenciales en la consola](#screenscraper-en-rocknix). Cada instalación usa sus propios datos.
La biblioteca y las imágenes locales siguen disponibles sin esa configuración.

## ROCKNIX

Si Pocket UI ya se actualizó a **1.0.2**, instalá este paquete directamente sobre esa versión.
Si quedaron archivos del instalador anterior en `roms/ports`, reemplazá juntos los dos scripts y la
carpeta `pocket-ui-rental`. No hace falta volver a 1.0.1. La restauración de este paquete vuelve a
**1.0.2**. Tanto la instalación como la restauración conservan las preferencias, los alquileres y las
credenciales locales de ScreenScraper.

1. Comprobá que Pocket UI y pocket-core sean 1.0.2. Si tenés una versión anterior, usá la vía de
   actualización oficial hasta esa versión. Si tenés una versión posterior, conservala y esperá un paquete
   compatible. Terminá cualquier actualización pendiente. Con la consola apagada, hacé una copia de la
   tarjeta, en particular de la configuración y las partidas. Usá alimentación estable.
2. Verificá el SHA-256 del ZIP de **ROCKNIX**. Descomprimí su contenido dentro de `roms/ports` por Samba o
   con la tarjeta en una computadora. Deben quedar juntos `Install Pocket UI Rental.sh`,
   `Restore Pocket UI Rental.sh` y la carpeta `pocket-ui-rental`. Conservá los nombres.
3. Cerrá cualquier juego. Volvé a EmulationStation manteniendo **SELECT + START** desde el menú de
   Pocket UI. Si hace falta, actualizá las listas de juegos. En **Ports**, ejecutá **Install Pocket UI Rental**.
   Esperá el mensaje de instalación correcta y reiniciá ROCKNIX.
4. Buscá **Videoclub** al final de Inicio o dentro de **Curator** si usás Lens o la vista de mueble. Si todavía
   se está leyendo la biblioteca, esperá unos segundos y volvé a entrar.

**Para volver atrás**, ejecutá **Restore Pocket UI Rental** desde Ports y reiniciá. Si no podés entrar a
Ports y tenés SSH habilitado, podés usar el mismo instalador o restaurador desde la consola de ROCKNIX.
Elegí un solo comando según lo que quieras hacer.

```sh
bash "/storage/roms/ports/Install Pocket UI Rental.sh"
bash "/storage/roms/ports/Restore Pocket UI Rental.sh"
```

El instalador copia la versión activa a una carpeta nueva dentro de `/storage/pocket-ui/releases`, deja
intacta la original, reemplaza el ejecutable de la interfaz en la copia y comprueba su versión y SHA-256
antes de cambiar el enlace `current`. Dejá espacio para otra copia de la versión activa. Ante un error,
leé el mensaje y conservá la carpeta original y el restaurador. Restaurar conserva el historial y las
copias de los ejecutables. Para usar las actualizaciones oficiales de Pocket UI, restaurá primero el original.
Esta compilación aparece como desarrollo y mantiene intacta la verificación de firmas del proyecto.

## ScreenScraper en ROCKNIX

Después de instalar Rental, activá temporalmente **Acceso remoto (SSH)** en los ajustes de Pocket UI.
Desde una computadora de tu red, ejecutá el comando SSH que muestra la consola y verificá el equipo al
conectarte. En esa terminal, ejecutá esta línea sin agregarle ningún dato.

```sh
/storage/pocket-ui/pocket-ui --screenscraper-dev set
```

Ingresá, en orden, el **DEVID**, el **DEVPASSWORD** y el **SOFTNAME** autorizado por ScreenScraper para tu
aplicación. Los tres campos se leen sin eco. Pulsá Enter al terminar cada uno. Son datos de desarrollador,
distintos de la cuenta de jugador. No los pegues en el chat, en un comando, en GitHub ni en la carpeta Ports.
Si cambiás de credenciales, repetí el mismo comando.

Para verificar la configuración, ejecutá ambos comandos con el juego y las descargas cerrados.

```sh
/storage/pocket-ui/pocket-ui --screenscraper-dev status
/storage/pocket-ui/pocket-ui --screenscraper-dev check
```

**status** revisa el archivo local. **check** solicita la lista de sistemas por HTTPS a ScreenScraper y
consume cuota. No envía juegos, rutas ni la cuenta del jugador. Solo confirma éxito cuando recibe una lista
válida. Si falla, comprobá la conexión, la fecha y los datos registrados. Reiniciá Pocket UI, entrá en
**Ajustes → Juegos → Carátulas y descargas → ScreenScraper** y elegí qué descargar. Desactivá SSH al terminar.

Para eliminar los datos guardados, ejecutá `/storage/pocket-ui/pocket-ui --screenscraper-dev remove` y
reiniciá Pocket UI. Hacelo antes de compartir la tarjeta o restaurar la versión original si no los vas a usar.
El restaurador conserva la configuración privada. El archivo local
`/storage/.config/pocket-ui-rental/screenscraper-dev` tiene permisos 0600 dentro de una carpeta 0700.
Se guarda sin cifrar. Quien tenga acceso de administrador o pueda leer la tarjeta físicamente podría
recuperarlo. No compartas copias de tu tarjeta configurada. Distribuí solo los ZIP limpios y su código fuente.

## Cómo jugar

- **Estantería** → elegí consola y juego → **A** para alquilar. Izquierda y derecha cambian de consola.
  La visita termina al volver al menú del videoclub. Los juegos siguen disponibles en la biblioteca normal.
- **Mis alquileres** → **A** para jugar con tus ajustes actuales. **X** para devolver, elegí el resultado
  y confirmá con **A**. **B** cancela. Los alquileres siguen activos aunque cambie el ciclo.
- **Devoluciones** → **A** permite volver a ofrecer un título completado. Los abandonados esperan
  cuatro ciclos y los que dejaste sin terminar pueden reaparecer en el ciclo siguiente.
- **Reglas de alquiler** → izquierda y derecha para editar, **A** guarda, **B** descarta. Por defecto
  hay hasta cinco ofertas por consola cada siete días, tres alquileres activos y tres por visita.
  Se prioriza la variedad con hasta dos títulos del mismo género y uno por saga cuando hay suficientes
  alternativas. Debajo de las reglas generales se puede elegir la cantidad por consola. Para volver al
  valor general, bajá de uno. Cambiar los criterios de selección vuelve a generar las ofertas.

El videoclub usa el calendario local y los juegos que ya tenés. No aparece en modo infantil ni con la
biblioteca vacía. Guarda reglas, títulos, rutas locales, fechas e historial en `rentals-v1.json` en la carpeta
de datos de Pocket UI (en ROCKNIX, normalmente `/storage/.config/pocket-ui`). Ese archivo es privado.
Evitá publicarlo al reportar problemas. La función no necesita cuentas, servicios externos, claves ni ROMs
adicionales. La devolución no modifica tus partidas ni los estados de la biblioteca.

## BaseOS y otras tarjetas

Usá el ZIP **BaseOS** para Pocket UI 1.0.2 con la estructura `pocket-ui/app/bin`. El instalador de tarjeta
también reconoce las estructuras equivalentes de TrimUI y dArkOS (`ports/pocket-ui`). Son objetivos
experimentales. Usá siempre el paquete ROCKNIX si tenés ROCKNIX.

Con la consola apagada, hacé una copia de la tarjeta, montala en la computadora y descomprimí el ZIP
en la computadora. Desde la carpeta extraída `pocket-ui-rental`, ejecutá
`python3 card.py "/ruta/a/la/tarjeta"` (Python 3.9 o posterior). Indicá la raíz de la tarjeta que contiene la
aplicación. Para restaurar usá `python3 card.py "/ruta/a/la/tarjeta" --restore`. Expulsá la tarjeta de forma
segura antes de encender. Conservá la carpeta `rental-backup-1.0.2` en la tarjeta y el ZIP de esta versión.

## English

Community preview for an **existing Pocket UI 1.0.2** installation. The priority is ROCKNIX on the
Anbernic RG34XXSP. Host simulations cover 720 × 480. Physical installation, recovery, buttons, emulator
launch, saves and suspend still need testing on every target. Back up the card first, check the ZIP's
SHA-256, finish pending updates, allow space for a second copy of the current release and use stable power.
Keep newer installations on their own versions. If the official updater already installed 1.0.2, use
this package directly and replace both old ROCKNIX scripts and their companion folder together. Restore
returns to the original 1.0.2. Local settings, rental history and ScreenScraper credentials stay in place.

- **ROCKNIX** — Extract the ROCKNIX ZIP directly into `roms/ports`, keeping both scripts and the adjacent
  `pocket-ui-rental` folder. Exit any game. Hold SELECT + START in Pocket UI to open EmulationStation.
  Refresh gamelists and run **Ports → Install Pocket UI Rental**. Wait for success and restart. To undo,
  run **Restore Pocket UI Rental** in Ports and restart. Over SSH, run the matching Bash command above.
  The installer checks the current frontend and pocket-core, stages a copy of the release and switches
  `current` after verification. Keep the restore script and original release.
- **BaseOS** — For a 1.0.2 ARM64 card with `pocket-ui/app/bin`, turn off the device and mount the card on
  a computer. Extract the BaseOS ZIP on the computer. Inside `pocket-ui-rental`, run
  `python3 card.py "/path/to/card"` with Python 3.9+. The same layout on TrimUI and under `ports/pocket-ui`
  on dArkOS is experimental. Keep `rental-backup-1.0.2`. Run the same command with `--restore` to undo.
  Always eject safely.
- Restore the original frontend before official app updates. Local artwork stays in place.
  This development build leaves upstream signature checks in place.
  Both methods keep the existing core, system setup and saves. Restoring leaves the rental ledger on disk.

Find **Video club** at the end of Home or under **Curator** with Lens or Cabinet, outside Kids Mode. Under **Rental shelf**
press **A** on a game to rent it. Go back to the club menu to end a visit. In **My rentals**, **A** plays
and **X** opens the return options. **Return history** lets you enable replay after completion. **Rental rules**
uses Left/Right, **A** to save and **B** to cancel. Defaults are five offers per system, seven days, three active,
three per visit, two of each genre and one per series where possible, and four cycles after abandoning.
The regular library stays available. Keep the local `rentals-v1.json` private as it contains game paths and history.

### Optional ScreenScraper setup on ROCKNIX

Enable temporary SSH access in Settings and connect from a trusted computer using the SSH command on
the handheld. Run `/storage/pocket-ui/pocket-ui --screenscraper-dev set` with no additional arguments.
Enter the developer ID, developer password and registered software name in order. All input is hidden.
Use the same command with `status` instead of `set` to check private storage, then `check` to request the
system list over HTTPS. That request uses quota and sends no game data or player login. Restart Pocket UI
and open **Settings → Games → Box art & downloads → ScreenScraper**. Turn off SSH after use.

Use `remove` and restart before giving away a card. Restoration keeps the local file. This build uses
`/storage/.config/pocket-ui-rental/screenscraper-dev` (0600 under 0700), outside the app's data folder.
It is unencrypted and accessible to root and anyone with physical card access. A filesystem without private
Unix permissions is unsuitable for this feature. Share clean packages and source only.

### Before calling a device tested

Use a spare copy of a configured card. Verify existing favourites, keys and saves before and after install.
Check the first console still opens with **A**, rent a game, restart and check the loan survives. Launch it,
confirm actual gameplay and load an existing save. Check lid sleep and resume, quit normally, return the game
and restore the original frontend. Check the same settings and save again. Record the device revision, OS and
Pocket UI version with the results. Keep personal paths, files and logs private.

## Build and test

Use the repository's Linux build dependencies, Rust with the AArch64 GNU target, cargo-zigbuild, Zig and Python 3.11+ for packaging.
From a clean checkout of this fork, with the release version environment variable unset, run the following
commands from the repository root. Use separate target directories so the two binaries stay distinct.

```bash
set -e
unset POCKETUI_VERSION POCKETUI_SCREENSCRAPER_DEVID POCKETUI_SCREENSCRAPER_DEVPASSWORD POCKETUI_SCREENSCRAPER_SOFTNAME
cargo test --locked --bin pocket-ui
cargo test --locked --lib -- screenscraper:: shelf:: i18n:: manual:: curator::
cargo test --locked --test user_journeys -- rentals_keep_the_first_console
cargo build --locked --bin pocket-ui
python3 -I deploy/rental/test_install.py
python3 -I deploy/rental/test_ui.py
python3 -I deploy/rental/test_credentials.py
python3 -I scripts/i18n-extract.py --check src/app_rentals.rs src/app_rentals/model.rs src/app_curator.rs
out=$(mktemp -d)
scripts/licence-files.sh "$out/licences"
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32
for edition in rocknix card; do
    (
        export CARGO_TARGET_DIR="$out/$edition"
        source scripts/release-rustflags.sh
        target=aarch64-unknown-linux-gnu
        if [[ $edition == rocknix ]]; then
            cargo zigbuild --locked --release --target "$target.2.38" --bin pocket-ui
        else
            cargo zigbuild --locked --release --target "$target.2.33" --features brick --bin pocket-ui
        fi
        ui="$CARGO_TARGET_DIR/$target/release/pocket-ui"
        sh scripts/check-binary-paths.sh "$ui"
        python3 -I deploy/rental/pack.py "$edition" "$ui" "$out/licences" "$out/$edition.zip"
    )
done
git archive --format=tar.gz --prefix=pocket-ui-rental/ HEAD -o "$out/source.tar.gz"
(cd "$out" && sha256sum rocknix.zip card.zip source.tar.gz > SHA256SUMS.txt)
echo "$out"
```

To test an upgrade, set `POCKETUI_RENTAL_PREVIOUS` to an older Rental executable when running
`test_ui.py`. The previous build creates the loan, then the current build reopens the same test library
and checks the loan and shelf before returning the game. Both executables must use the same architecture.

Distribute the matching source archive and checksums with both ZIPs. Each ZIP contains notices and a source
link pinned to the packaging commit. No ROMs or emulator binaries are supplied by these overlays.
