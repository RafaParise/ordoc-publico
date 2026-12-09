//! Tela "Relatório do aluno": tudo o que UM estudante fez e o que falta nas plataformas, pronto para copiar
//! (coordenação, responsáveis, conselho). Lê só quando o professor toca em "Gerar". O documento fica cifrado no
//! aparelho; a tela guarda escola e turma para a próxima vez (nunca o nome do estudante).

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::relatorio_aluno::RelatorioAluno;
use serde::{Deserialize, Serialize};

use crate::ponte::{chamar, copiar, tem_tauri, SO_NO_APP};

#[derive(Serialize)]
struct Nada {}

#[derive(Serialize)]
struct Pedido {
    nome: String,
    turma: String,
    escola: String,
    #[serde(rename = "atualizarEp")]
    atualizar_ep: bool,
}

#[derive(Deserialize, Clone, PartialEq)]
struct TurmaEscolha {
    escola: String,
    turma: String,
    alunos: Vec<String>,
}

fn guardado(chave: &str) -> String {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(chave).ok().flatten())
        .unwrap_or_default()
}

fn guardar(chave: &str, valor: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(chave, valor);
    }
}

#[component]
pub fn TelaRelatorio() -> impl IntoView {
    let nome = RwSignal::new(String::new());
    let turma = RwSignal::new(guardado("ordoc.relatorio.turma"));
    let escola = RwSignal::new(guardado("ordoc.relatorio.escola"));
    let atualizar_ep = RwSignal::new(false);
    let fundo = expect_context::<crate::tarefas::Tarefas>();
    let lendo = fundo.rodando(&["relatorio_aluno"]);
    let situacao = RwSignal::new(String::new());
    let rel = RwSignal::new(None::<RelatorioAluno>);
    // turmas e estudantes para escolher por toque (a lista fica no aparelho)
    let escolhas = RwSignal::new(Vec::<TurmaEscolha>::new());
    spawn_local(async move {
        if let Ok(v) = chamar::<Vec<TurmaEscolha>>("relatorio_escolhas", Nada {}).await {
            escolhas.set(v);
        }
    });
    if tem_tauri() {
        spawn_local(async move {
            if let Ok(Some(r)) = chamar::<Option<RelatorioAluno>>("relatorio_aluno_ultimo", Nada {}).await {
                situacao.set("Último relatório gerado neste aparelho.".into());
                rel.set(Some(r));
            }
        });
    }
    let gerar = move || {
        if !tem_tauri() {
            situacao.set(SO_NO_APP.into());
            return;
        }
        guardar("ordoc.relatorio.turma", &turma.get_untracked());
        guardar("ordoc.relatorio.escola", &escola.get_untracked());
        situacao.set(if atualizar_ep.get_untracked() {
            "Lendo a EP de novo e o Tarefa SP, uma página por vez (pode levar alguns minutos)…".into()
        } else {
            "Lendo o Tarefa SP e juntando com a última leitura da EP…".into()
        });
        let p = Pedido { nome: nome.get_untracked(), turma: turma.get_untracked(), escola: escola.get_untracked(), atualizar_ep: atualizar_ep.get_untracked() };
        let etapa = situacao.get_untracked();
        let args = serde_json::to_value(&p).unwrap_or_default();
        // o aviso do fim nunca leva o nome do estudante (a faixa aparece em qualquer tela)
        fundo.rodar_com::<RelatorioAluno>(
            "Relatório do aluno",
            &etapa,
            crate::Tela::RelatorioAluno,
            "relatorio_aluno",
            args,
            |_| "Pronto para conferir e copiar".to_owned(),
            move |r| match r {
                Ok(r) => {
                    situacao.set("Pronto. Confira antes de mandar: o documento tem dado pessoal do estudante.".into());
                    rel.set(Some(r));
                }
                Err(e) => situacao.set(e),
            },
        );
    };
    let copiar_doc = move |_| {
        if let Some(r) = rel.get_untracked() {
            copiar(&r.texto);
            situacao.set("Documento copiado: cole no Docs, no e-mail ou na conversa.".into());
        }
    };
    view! {
        <section class="relatorio">
            <p class="meta"><b>"1. Turma"</b></p>
            <div class="chips">
                {move || {
                    let lista = escolhas.get();
                    if lista.is_empty() {
                        return view! { <p class="meta">"Nenhuma turma conhecida ainda: abra o Diário (aulas do dia) ou leia a EP uma vez. Ou escreva abaixo."</p> }.into_any();
                    }
                    lista
                        .into_iter()
                        .map(|t| {
                            let (e, tu) = (t.escola.clone(), t.turma.clone());
                            let (e2, tu2) = (e.clone(), tu.clone());
                            let rotulo = if e.is_empty() { tu.clone() } else { format!("{tu} · {e}") };
                            view! {
                                <button class="chip turma" class:sel=move || turma.get() == tu2 && escola.get() == e2
                                    on:click=move |_| { turma.set(tu.clone()); escola.set(e.clone()); nome.set(String::new()); }>
                                    {rotulo}
                                </button>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>
            {move || {
                let t = turma.get();
                if t.is_empty() {
                    return ().into_any();
                }
                let e = escola.get();
                let alunos = escolhas.with(|l| l.iter().find(|x| x.turma == t && x.escola == e).map(|x| x.alunos.clone()).unwrap_or_default());
                if alunos.is_empty() {
                    return view! { <p class="meta">"Sem a lista desta turma neste aparelho: marque “Ler a EP de novo” e escreva o nome abaixo."</p> }.into_any();
                }
                view! {
                    <p class="meta"><b>"2. Estudante"</b>" (um toque gera o relatório)"</p>
                    <div class="chips">
                        {alunos.into_iter().map(|n| {
                            let n2 = n.clone();
                            let n3 = n.clone();
                            view! {
                                <button class="chip" class:sel=move || nome.get() == n3 disabled=move || lendo.get()
                                    on:click=move |_| { nome.set(n2.clone()); gerar(); }>{n}</button>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
            <details class="relatorio-escrever">
                <summary>"Escrever o nome, a turma ou a escola"</summary>
                <div class="relatorio-form">
                <label>"Estudante (nome e sobrenome)"
                    <input type="text" autocomplete="off" prop:value=move || nome.get() on:input=move |ev| nome.set(event_target_value(&ev)) />
                </label>
                <label>"Turma"
                    <input type="text" placeholder="2º C" prop:value=move || turma.get() on:input=move |ev| turma.set(event_target_value(&ev)) />
                </label>
                <label>"Escola"
                    <input type="text" prop:value=move || escola.get() on:input=move |ev| escola.set(event_target_value(&ev)) />
                </label>
                </div>
            </details>
            <div class="relatorio-form">
                <label class="relatorio-check">
                    <input type="checkbox" prop:checked=move || atualizar_ep.get() on:change=move |ev| atualizar_ep.set(event_target_checked(&ev)) />
                    "Ler a EP de novo antes (alguns minutos)"
                </label>
                <button class="botao primario" disabled=move || lendo.get() on:click=move |_| gerar()>
                    {move || if lendo.get() { "Gerando…" } else { "Gerar relatório" }}
                </button>
            </div>
            <p class="relatorio-msg">{move || situacao.get()}</p>
            {move || {
                let p = rel.with(|r| r.as_ref().map(|r| r.parecidos.clone()).unwrap_or_default());
                (!p.is_empty()).then(|| view! {
                    <div class="relatorio-parecidos">
                        <p>"Não achei esse nome na turma. É um destes? Toque para gerar de novo:"</p>
                        {p.into_iter().map(|n| {
                            let n2 = n.clone();
                            view! { <button class="chip" on:click=move |_| { nome.set(n2.clone()); atualizar_ep.set(false); gerar(); }>{n}</button> }
                        }).collect::<Vec<_>>()}
                    </div>
                })
            }}
            {move || rel.get().map(|r| {
                let classe = match r.situacao.as_str() {
                    "Crítico" => "selo selo-critico",
                    "Atenção" => "selo selo-atencao",
                    _ => "selo selo-ok",
                };
                let texto = r.texto.clone();
                view! {
                    <article class="relatorio-doc">
                        <header>
                            <span class=classe>{r.situacao.clone()}</span>
                            <strong>{format!("{} de {} atividades entregues", r.entregues, r.cobraveis)}</strong>
                            <button class="botao primario" on:click=copiar_doc>"Copiar o documento"</button>
                        </header>
                        {r.secoes.into_iter().map(|s| view! {
                            <h3>{s.titulo}</h3>
                            <ul>
                                {s.linhas.into_iter().map(|l| view! { <li>{if l.is_empty() { "______________________________".to_owned() } else { l }}</li> }).collect::<Vec<_>>()}
                            </ul>
                        }).collect::<Vec<_>>()}
                        <details>
                            <summary>"Texto para selecionar e copiar à mão"</summary>
                            <textarea readonly rows="14">{texto}</textarea>
                        </details>
                    </article>
                }
            })}
        </section>
    }
}
