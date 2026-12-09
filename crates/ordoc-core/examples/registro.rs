//! Mostra o registro de aula que o Ordoc monta para uma aula do escopo-sequência (texto público da SEDUC; sem dado de
//! estudante). Uso: `cargo run -p ordoc-core --example registro -- logica 4 24 1 [tarefa]`

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let comp = a.first().map_or("logica", String::as_str);
    let num = |i: usize, padrao: u32| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(padrao);
    let (bim, sem, aula) = (num(1, 4), num(2, 24), num(3, 1));
    let tarefa = a.get(4).is_some_and(|x| x == "tarefa");
    match ordoc_core::escopo::rascunho(comp, bim, sem, aula, tarefa) {
        Some(r) => match ordoc_core::registro_aula::montar_texto(&r) {
            Ok(t) => println!("{t}\n\n({} caracteres)", t.chars().count()),
            Err(e) => eprintln!("erro: {e}"),
        },
        None => eprintln!("aula não existe no escopo: {comp} B{bim} S{sem} A{aula}"),
    }
}
