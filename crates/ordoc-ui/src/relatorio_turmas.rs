//! Relatório do ano por turma (25/11/2026): quem está em risco de reprovar por falta (presença abaixo de 75%) ou por
//! nota (média estimada abaixo de 5), com a ação sugerida. Dados da leitura da EP, guardados cifrados no aparelho.
//! Nomes só aparecem depois do toque "Mostrar nomes" (a tela pode estar compartilhada); antes, só contagens.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::relatorio_turma::{Risco, TurmaRelatorio};
use serde::Serialize;

use crate::ponte::chamar;
use crate::Tela;

#[derive(Serialize)]
struct Nada {}

fn rotulo(r: Risco) -> &'static str {
    match r {
        Risco::Falta => "faltas acima de 25%",
        Risco::Nota => "atividades da plataforma: média abaixo de 5 contando o que falta",
        Risco::AtencaoFalta => "faltas entre 20% e 25%",
    }
}

fn num(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

#[component]
pub fn RelatorioTurmas() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<Vec<TurmaRelatorio>, String>>>(None);
    spawn_local(async move { set_dados.set(Some(chamar::<Vec<TurmaRelatorio>>("relatorio_turmas", Nada {}).await)) });
    let nomes = RwSignal::new(false);
    let ir = use_context::<WriteSignal<Tela>>();
    let conteudo = move || match dados.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(turmas)) if turmas.is_empty() => view! {
            <p class="explica">"Sem leitura da plataforma EP neste aparelho: em Painel do aluno, toque em Ler agora."</p>
        }
        .into_any(),
        Some(Ok(turmas)) => {
            let blocos = turmas
                .into_iter()
                .map(|t| {
                    let total_risco = t.risco_falta + t.risco_nota;
                    let cor = if t.risco_falta > 0 { "regua-vermelha" } else if total_risco + t.atencao_falta > 0 { "regua-amarela" } else { "regua-verde" };
                    let resumo = if t.com_faltas == 0 {
                        format!(
                            "{} aluno(s): {} em risco por nota; a leitura não trouxe as faltas (confira no Diário de Classe)",
                            t.alunos, t.risco_nota
                        )
                    } else {
                        format!(
                            "{} aluno(s): {} em risco por falta, {} por nota, {} em atenção",
                            t.alunos, t.risco_falta, t.risco_nota, t.atencao_falta
                        )
                    };
                    let lista = t.em_risco.clone();
                    view! {
                        <details class=format!("topico {cor}")>
                            <summary>
                                <span class="topico-nome">{t.turma.clone()}</span>
                                <span class="topico-pct mono">{total_risco.to_string()}</span>
                                <span class="topico-resumo">{resumo}</span>
                            </summary>
                            {move || {
                                if !nomes.get() {
                                    return view! { <p class="dica">"Toque em Mostrar nomes (no alto) para ver quem e o que fazer."</p> }.into_any();
                                }
                                lista
                                    .iter()
                                    .map(|a| {
                                        let ms = a
                                            .materias
                                            .iter()
                                            .map(|m| {
                                                let riscos = m.riscos.iter().map(|r| rotulo(*r)).collect::<Vec<_>>().join(", ");
                                                let numeros = [
                                                    m.faltas_pct.map(|x| format!("faltas {}%", num(x))),
                                                    m.media_estimada.map(|x| format!("média {}", num(x))),
                                                    (m.pendentes > 0).then(|| format!("{} pendente(s)", m.pendentes)),
                                                ]
                                                .into_iter()
                                                .flatten()
                                                .collect::<Vec<_>>()
                                                .join(" · ");
                                                view! {
                                                    <li>
                                                        <strong>{m.materia.clone()}</strong>": " {riscos} " (" {numeros} "). "
                                                        <span class="dica">{m.acao.clone()}</span>
                                                    </li>
                                                }
                                            })
                                            .collect::<Vec<_>>();
                                        view! {
                                            <div class="aluno-risco">
                                                <span class="nome-aluno">{a.nome.clone()}</span>
                                                <ul class="lista-curta">{ms}</ul>
                                            </div>
                                        }
                                    })
                                    .collect::<Vec<_>>()
                                    .into_any()
                            }}
                        </details>
                    }
                })
                .collect::<Vec<_>>();
            view! { {blocos} }.into_any()
        }
    };
    view! {
        <section class="cartao">
            <h3>"Relatório do ano por turma (plataforma EP)"</h3>
            <p class="dica">"Quem pode reprovar por falta (presença abaixo de 75%, LDB art. 24, VI) e quem está com as atividades da plataforma abaixo de 5 (o que não fez conta como zero). A nota do bimestre é a do Diário de Classe: aqui é o alerta para cobrar as atividades a tempo. Ação: compensação de ausências ou plano de recuperação, na forma do regimento."</p>
            <div class="chips">
                <button class="chip" on:click=move |_| nomes.update(|n| *n = !*n)>
                    {move || if nomes.get() { "Esconder nomes" } else { "Mostrar nomes" }}
                </button>
                <button class="chip" on:click=move |_| { if let Some(ir) = ir { ir.set(Tela::Planos); } }>"Planos e aulas"</button>
            </div>
            {conteudo}
        </section>
    }
}
