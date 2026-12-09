//! Aula de última hora do escopo oficial: `cargo run -p ordoc-core --example aula_eventual -- COMPONENTE [AAAA-MM-DD] [aula]`
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let comp = a.first().map(String::as_str).unwrap_or("redes");
    let data = a.get(1).map(String::as_str).unwrap_or("2026-11-25");
    let n = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1);
    match ordoc_core::planos_apoio::aula_eventual(comp, data, n) {
        Some(t) => println!("{t}"),
        None => eprintln!("sem aula oficial para {comp} em {data}"),
    }
}
