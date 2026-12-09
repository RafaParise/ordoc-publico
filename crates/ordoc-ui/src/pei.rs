//! Cartão "Estudantes com PEI": o Ordoc lê os PEI da pasta da escola NO APARELHO e diz qual versão do registro
//! adaptado entregar a cada estudante (A = TEA, B = deficiência intelectual, C = dificuldade de aprendizagem). Os
//! nomes aparecem só aqui, recolhidos; o professor confere no PEI antes de entregar.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::pei::VisaoPei;
use serde::Serialize;

use crate::ponte::chamar;
use crate::tarefas;
use crate::Tela;

#[derive(Serialize)]
struct Nada {}

#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
struct PastaPei {
    pasta: String,
    #[serde(default)]
    dentro: String,
}

#[derive(Serialize)]
struct ArgsPastas {
    pastas: Vec<PastaPei>,
}

/// "Onde estão os PEI": até 3 pastas (cada escola pode ter a sua). Escreve uma vez; depois é só "Ler os PEI".
#[component]
fn OndeEstaoOsPei(situacao: RwSignal<String>) -> impl IntoView {
    let linhas = RwSignal::new(vec![PastaPei::default(); 3]);
    spawn_local(async move {
        if let Ok(mut v) = chamar::<Vec<PastaPei>>("pei_pastas", Nada {}).await {
            v.resize(3, PastaPei::default());
            let _ = linhas.try_set(v);
        }
    });
    let salvar = move |_| {
        let pastas = linhas.get_untracked();
        spawn_local(async move {
            let r = chamar::<Vec<PastaPei>>("pei_pastas_salvar", ArgsPastas { pastas }).await;
            let _ = situacao.try_set(match r {
                Ok(v) => format!("{} pasta(s) de PEI salvas. Agora toque em Ler os PEI.", v.len()),
                Err(e) => e,
            });
        });
    };
    let campos = (0..3)
        .map(|i| {
            view! {
                <div class="campo-data">
                    <span>{format!("Pasta {} — começo do nome em Compartilhados comigo", i + 1)}</span>
                    <input type="text" maxlength="200"
                        prop:value=move || linhas.with(|l| l[i].pasta.clone())
                        on:change=move |ev| { let v = event_target_value(&ev); linhas.update(|l| l[i].pasta = v); } />
                    <span>"Subpasta (ex.: TÉCNICO/Seu nome/PEI) — opcional"</span>
                    <input type="text" maxlength="300"
                        prop:value=move || linhas.with(|l| l[i].dentro.clone())
                        on:change=move |ev| { let v = event_target_value(&ev); linhas.update(|l| l[i].dentro = v); } />
                </div>
            }
        })
        .collect_view();
    view! {
        <details>
            <summary>"Onde estão os PEI"</summary>
            <p class="meta">
                "Vale a pasta do cartão Documentação da escola se nenhuma for escrita aqui. Todo arquivo numa pasta "
                "de PEI, elegíveis, AEE, educação especial ou laudos é lido; o modelo em branco fica de fora."
            </p>
            {campos}
            <button class="botao" on:click=salvar>"Salvar as pastas"</button>
        </details>
    }
}

#[component]
pub fn CartaoPei() -> impl IntoView {
    let dados = RwSignal::new(None::<Result<VisaoPei, String>>);
    let recarregar = move || {
        spawn_local(async move {
            let r = chamar::<VisaoPei>("pei", Nada {}).await;
            let _ = dados.try_set(Some(r));
        });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let lendo = fundo.rodando(&["atualizar_pei"]);
    let situacao = RwSignal::new(String::new());
    let ler = move |_| {
        situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("PEI", "Procurando os PEI na pasta da escola…", Tela::OneDrive, "atualizar_pei", String::clone, move |r| {
            let _ = situacao.try_set(r.unwrap_or_else(|e| e));
            recarregar();
        });
    };
    let apagar = move |_| {
        spawn_local(async move {
            let r = chamar::<()>("pei_apagar", Nada {}).await;
            let _ = situacao.try_set(match r {
                Ok(()) => "Leitura dos PEI apagada do aparelho.".into(),
                Err(e) => e,
            });
            recarregar();
        });
    };
    let corpo = move || match dados.get() {
        None => ().into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) if v.estudantes.is_empty() => view! {
            <p class="explica">
                "O Ordoc abre os PEI da pasta da escola (a mesma do cartão Documentação da escola) aqui no aparelho e "
                "diz qual versão do registro adaptado entregar: A para TEA, B para deficiência intelectual, C para "
                "dificuldade de aprendizagem. O laudo não sai do aparelho."
            </p>
        }
        .into_any(),
        Some(Ok(v)) => {
            let turmas = v
                .turmas
                .iter()
                .map(|t| {
                    let conferir = if t.sem_versao > 0 { format!(" · {} para conferir", t.sem_versao) } else { String::new() };
                    view! {
                        <li>
                            <b>{format!("{}: ", t.turma)}</b>
                            {format!("{} PEI · A {} · B {} · C {}{conferir}", t.total, t.a, t.b, t.c)}
                        </li>
                    }
                })
                .collect_view();
            let linhas = v
                .estudantes
                .iter()
                .map(|e| {
                    let versao = if e.versao.is_empty() { "—".to_owned() } else { format!("versão {}", e.versao) };
                    let perfis = e.perfis.iter().map(|p| p.rotulo()).collect::<Vec<_>>().join(", ");
                    let detalhe = if e.observacao.is_empty() { perfis } else { e.observacao.clone() };
                    view! {
                        <li>
                            <b>{format!("{} ({}): {versao}", e.estudante, e.turma)}</b>
                            <span class="meta">{format!(" {detalhe}")}</span>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <ul class="marcos">{turmas}</ul>
                <details>
                    <summary>"Por estudante (só nesta tela)"</summary>
                    <ul class="lista-pei">{linhas}</ul>
                    <p class="meta">
                        "A sugestão vem das palavras do laudo (TEA/autismo, deficiência intelectual, dislexia, "
                        "discalculia, TDAH...). Com mais de um, vale a de mais apoio (B, depois A, depois C). Confira no PEI."
                    </p>
                    <button class="botao" on:click=apagar>"Apagar esta leitura do aparelho"</button>
                </details>
                <p class="meta">{format!("Lido em {}", v.atualizado)}</p>
            }
            .into_any()
        }
    };
    view! {
        <article class="item">
            <header>
                <h3>"Estudantes com PEI (registro adaptado)"</h3>
                <button class="botao" on:click=ler disabled=move || lendo.get()>
                    {move || if lendo.get() { "Lendo…" } else { "Ler os PEI" }}
                </button>
            </header>
            {corpo}
            <OndeEstaoOsPei situacao=situacao/>
            <p class="meta">{move || situacao.get()}</p>
        </article>
    }
}
