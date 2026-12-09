//! Gera os planos de recuperação e de compensação de ausências (Markdown) numa pasta:
//! `cargo run -p ordoc-core --example planos_apoio -- PASTA [bimestre] [componente=Escola|Turma ...]`
//! Sem dado de estudante: só o escopo oficial. Ex.: `... -- saida 4 redes="EE Exemplo|2ª A"`.

use ordoc_core::planos_apoio::{plano_compensacao, plano_recuperacao, COMPONENTES};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(pasta) = args.first() else {
        eprintln!("uso: planos_apoio PASTA [bimestre] [componente=Escola|Turma ...]");
        std::process::exit(2);
    };
    let bimestres: Vec<u32> = match args.get(1).and_then(|b| b.parse().ok()) {
        Some(b) => vec![b],
        None => vec![1, 2, 3, 4],
    };
    let mut alvos: Vec<(String, String, String)> = args
        .iter()
        .skip(2)
        .filter_map(|a| {
            let (c, resto) = a.split_once('=')?;
            let (e, t) = resto.split_once('|').unwrap_or((resto, ""));
            Some((c.to_owned(), e.to_owned(), t.to_owned()))
        })
        .collect();
    if alvos.is_empty() {
        alvos = COMPONENTES.iter().map(|c| ((*c).to_owned(), String::new(), String::new())).collect();
    }
    if std::fs::create_dir_all(pasta).is_err() {
        eprintln!("não consegui criar {pasta}");
        std::process::exit(1);
    }
    let mut n = 0;
    for (c, escola, turma) in &alvos {
        let sufixo = if turma.is_empty() { String::new() } else { format!("-{}", turma.replace(['ª', ' '], "")) };
        for &b in &bimestres {
            for (tipo, texto) in [("recuperacao", plano_recuperacao(c, b, escola, turma)), ("compensacao", plano_compensacao(c, b, escola, turma))] {
                let Some(t) = texto else { continue };
                let arq = format!("{pasta}/{tipo}-{c}-{b}bim{sufixo}.md");
                if std::fs::write(&arq, t).is_ok() {
                    n += 1;
                }
            }
        }
    }
    println!("{n} planos em {pasta}");
}
