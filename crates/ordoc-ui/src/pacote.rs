//! Cartão "Pacote da aula (EP)": escolher a disciplina, a semana e a aula (botões, nada de digitar) e baixar da
//! plataforma EP o enunciado do Registro da Aula, o Pause e Responda com as respostas e os materiais. Só leitura,
//! com a EP aberta e logada em Portais. O pacote fica no aparelho; aqui aparecem só as contagens.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::escopo;
use serde::{Deserialize, Serialize};

use crate::ponte::chamar;
use crate::tarefas;
use crate::Tela;

#[derive(Serialize)]
struct Nada {}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct ResumoPacote {
    componente: String,
    codigo: String,
    curso: String,
    materiais: usize,
    tem_registro: bool,
    perguntas: usize,
    baixado_em: String,
}

const DISCIPLINAS: &[(&str, &str)] = &[
    ("redes", "Redes"),
    ("ageis", "Ágeis"),
    ("logica", "Lógica"),
    ("back", "Back-End"),
    ("front", "Front-End"),
    ("bd", "Banco de Dados"),
];

fn nome_da(componente: &str) -> &'static str {
    DISCIPLINAS.iter().find(|(c, _)| *c == componente).map_or("?", |(_, n)| n)
}

fn hoje_local() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

/// A semana de partida: a estimada pelo calendário para a disciplina, ou a última que o escopo tem.
fn semana_inicial(componente: &str, bimestre: u32) -> u32 {
    let (_, estimada) = escopo::semana_estimada_de(componente, &hoje_local());
    let semanas = escopo::semanas(componente, bimestre);
    if semanas.contains(&estimada) {
        estimada
    } else {
        semanas.last().copied().unwrap_or(estimada)
    }
}

#[component]
pub fn CartaoPacote() -> impl IntoView {
    let (bimestre, _) = escopo::semana_estimada(&hoje_local());
    let componente = RwSignal::new("redes".to_owned());
    let semana = RwSignal::new(semana_inicial("redes", bimestre));
    let aula = RwSignal::new(1u32);
    let lista = RwSignal::new(Vec::<ResumoPacote>::new());
    let situacao = RwSignal::new(String::new());
    let recarregar = move || {
        spawn_local(async move {
            if let Ok(v) = chamar::<Vec<ResumoPacote>>("pacotes", Nada {}).await {
                let _ = lista.try_set(v);
            }
        });
    };
    recarregar();

    let escolher = move |c: &'static str| {
        componente.set(c.to_owned());
        semana.set(semana_inicial(c, bimestre));
        aula.set(1);
    };
    let andar_semana = move |passo: i32| {
        let semanas = escopo::semanas(&componente.get_untracked(), bimestre);
        if let Some(i) = semanas.iter().position(|s| *s == semana.get_untracked()) {
            let j = (i as i32 + passo).clamp(0, semanas.len() as i32 - 1) as usize;
            semana.set(semanas[j]);
            aula.set(1);
        } else if let Some(s) = semanas.first() {
            semana.set(*s);
        }
    };
    let andar_aula = move |passo: i32| {
        let n = escopo::aulas_na_semana(&componente.get_untracked(), bimestre, semana.get_untracked()).max(1);
        aula.set((aula.get_untracked() as i32 + passo).clamp(1, n as i32) as u32);
    };
    let codigo = move || format!("S{}A{}", semana.get(), aula.get());
    let titulo = move || {
        escopo::aula(&componente.get(), bimestre, semana.get(), aula.get())
            .map(|a| a.titulo.clone())
            .unwrap_or_else(|| "aula fora do escopo oficial".to_owned())
    };

    let fundo = expect_context::<tarefas::Tarefas>();
    let baixando = fundo.rodando(&["pacote_baixar"]);
    let baixar = move |_| {
        situacao.set(tarefas::EM_FUNDO.to_owned());
        let args = serde_json::json!({ "componente": componente.get_untracked(), "codigo": codigo() });
        fundo.rodar_com::<String>("Pacote EP", "Baixando o pacote da aula na EP…", Tela::SalaDoFuturo, "pacote_baixar", args, String::clone, move |r| {
            let _ = situacao.try_set(r.unwrap_or_else(|e| e));
            recarregar();
        });
    };

    let botoes = DISCIPLINAS
        .iter()
        .map(|(c, nome)| {
            let c: &'static str = c;
            view! {
                <button class="botao" class:ativo=move || componente.get() == c on:click=move |_| escolher(c)>{*nome}</button>
            }
        })
        .collect_view();
    let baixados = move || {
        let l = lista.get();
        if l.is_empty() {
            return view! { <p class="meta">"Nenhum pacote baixado ainda."</p> }.into_any();
        }
        let itens = l
            .into_iter()
            .take(12)
            .map(|p| {
                let registro = if p.tem_registro { "com Registro" } else { "sem Registro" };
                view! {
                    <li>
                        <span class="mono">{p.codigo.clone()}</span>
                        {format!(" {} — {} material(is), {registro}, {} pergunta(s) · {}", nome_da(&p.componente), p.materiais, p.perguntas, p.baixado_em)}
                        <span class="meta">{format!(" ({})", p.curso.chars().take(40).collect::<String>())}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="marcos">{itens}</ul> }.into_any()
    };

    view! {
        <article class="item">
            <header>
                <h3>"Pacote da aula (EP)"</h3>
                <button class="botao" disabled=move || baixando.get() on:click=baixar>
                    {move || if baixando.get() { "Baixando…" } else { "Baixar o pacote" }}
                </button>
            </header>
            <p class="explica">
                "Baixa da plataforma EP o enunciado do Registro da Aula, o Pause e Responda com as respostas e os "
                "materiais da aula escolhida, para o registro do aluno falar a mesma língua da plataforma. Abra a EP "
                "logada em Portais antes. Só leitura."
            </p>
            <div class="escolha">{botoes}</div>
            <div class="seletor">
                <button class="botao" on:click=move |_| andar_semana(-1)>"◀"</button>
                <span class="mono">{move || format!("Semana {}", semana.get())}</span>
                <button class="botao" on:click=move |_| andar_semana(1)>"▶"</button>
                <button class="botao" on:click=move |_| andar_aula(-1)>"◀"</button>
                <span class="mono">{move || format!("Aula {}", aula.get())}</span>
                <button class="botao" on:click=move |_| andar_aula(1)>"▶"</button>
            </div>
            <p class="meta">{move || format!("{} · {}", codigo(), titulo())}</p>
            {baixados}
            <p class="meta">{move || situacao.get()}</p>
        </article>
    }
}
