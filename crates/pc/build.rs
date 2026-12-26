//! Mete en el .exe el icono, que hace `scripts\icono.ps1`, y su nombre y
//! versión: sin ellos, Windows lo llama «rustwaves.exe» en sus avisos.
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=icono.res");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        let de = |cual: &str| std::env::var(cual).expect("lo pone cargo");
        println!("cargo:rustc-link-arg-bins={}\\icono.res", de("CARGO_MANIFEST_DIR"));
        // Sus DLL salen solo de Windows: la portable se abre desde una carpeta
        // donde cualquiera puede dejar una falsa al lado, y «Arreglar» la abre
        // con permiso de administrador.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        let nombre = PathBuf::from(de("OUT_DIR")).join("nombre.res");
        let partes = ["MAJOR", "MINOR", "PATCH"].map(|p| de(&format!("CARGO_PKG_VERSION_{p}")).parse().expect("un número"));
        std::fs::write(&nombre, recurso(&ficha(&de("CARGO_PKG_VERSION"), partes))).expect("no se pudo escribir");
        println!("cargo:rustc-link-arg-bins={}", nombre.display());
    }
}

/// Un `.res` con esa ficha: la entrada vacía con la que empieza todos y la suya.
fn recurso(ficha: &[u8]) -> Vec<u8> {
    let mut res = Vec::new();
    // El tipo 16 es la versión, y solo puede llamarse 1.
    for (largo, tipo, nombre, marcas, idioma) in [(0, 0, 0, 0, 0), (ficha.len() as u32, 16, 1, 0x30, 0x409)] {
        res.extend([largo, 32].map(u32::to_le_bytes).concat());
        res.extend([0xFFFF, tipo, 0xFFFF, nombre, 0, 0, marcas, idioma, 0, 0, 0, 0].map(u16::to_le_bytes).concat());
    }
    res.extend(ficha);
    alinear(&mut res);
    res
}

/// La `VS_VERSIONINFO` de Windows.
fn ficha(version: &str, [a, b, c]: [u32; 3]) -> Vec<u8> {
    let (alta, baja) = (a << 16 | b, c << 16);
    // Firma, formato, la versión dos veces, máscara, marcas, sistema (Windows
    // de 32 y 64), que es un programa, y sin más detalle ni fecha.
    let fijo = [0xFEEF_04BD, 0x1_0000, alta, baja, alta, baja, 0x3F, 0, 0x4_0004, 1, 0, 0, 0];
    let textos = [
        ("FileDescription", "RustWaves"),
        ("FileVersion", version),
        ("ProductName", "RustWaves"),
        ("ProductVersion", version),
    ];
    let textos = textos.map(|(clave, valor)| {
        let valor = letras(valor);
        bloque(clave, 1, valor.len() / 2, &valor, &[])
    });
    // Inglés de Estados Unidos, en Unicode.
    let tabla = bloque("040904B0", 1, 0, &[], &textos);
    let idiomas = bloque("Translation", 0, 4, &[0x09, 0x04, 0xB0, 0x04], &[]);
    let partes = [bloque("StringFileInfo", 1, 0, &[], &[tabla]), bloque("VarFileInfo", 1, 0, &[], &[idiomas])];
    bloque("VS_VERSION_INFO", 0, 52, &fijo.map(u32::to_le_bytes).concat(), &partes)
}

/// Un trozo de la ficha: su largo, el de su valor, si es texto, su clave, el
/// valor y los de dentro, cada parte alineada a 4.
fn bloque(clave: &str, texto: u16, cuanto: usize, valor: &[u8], dentro: &[Vec<u8>]) -> Vec<u8> {
    let mut b = [0, cuanto as u16, texto].map(u16::to_le_bytes).concat();
    b.extend(letras(clave));
    for parte in std::iter::once(valor).chain(dentro.iter().map(Vec::as_slice)) {
        alinear(&mut b);
        b.extend(parte);
    }
    let largo = b.len() as u16;
    b[..2].copy_from_slice(&largo.to_le_bytes());
    b
}

/// En UTF-16, terminado en cero.
fn letras(texto: &str) -> Vec<u8> {
    texto.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn alinear(b: &mut Vec<u8>) {
    b.resize(b.len().next_multiple_of(4), 0);
}
