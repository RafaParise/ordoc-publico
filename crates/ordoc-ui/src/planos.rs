//! Planos e aulas (25/11/2026): plano de recuperação, plano de compensação de ausências e aula de última hora, do
//! escopo-sequência oficial 2026 que vem dentro do app. Tudo aqui mesmo, offline e sem modelo (o mesmo gerador que a
//! IA do Ordoc usa: `ordoc_core::planos_apoio`). Nada de estudante: escola e turma são opcionais e do professor.

use leptos::prelude::*;
use ordoc_core::planos_apoio::{aula_eventual, nome_componente, plano_compensacao, plano_recuperacao, COMPONENTES};

use crate::ponte::copiar;

/// Texto limpo para colar (WhatsApp, Word, Classroom): sem `#` nem `**`.
fn texto_limpo(md: &str) -> String {
    md.lines().map(|l| l.trim_start_matches('#').trim_start().replace("**", "").replace('*', "")).collect::<Vec<_>>().join("\n")
}

/// Markdown simples do gerador em blocos de tela: `#`/`##`/`###` viram títulos, `**x**` vira negrito, `- ` e `1. `
/// ficam como lista (só o que o `planos_apoio` escreve).
fn mostrar(md: &str) -> impl IntoView {
    let negrito = |linha: &str| {
        linha
            .split("**")
            .enumerate()
            .map(|(i, parte)| {
                let parte = parte.replace('*', "");
                if i % 2 == 1 { view! { <strong>{parte}</strong> }.into_any() } else { view! { <span>{parte}</span> }.into_any() }
            })
            .collect::<Vec<_>>()
    };
    md.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let t = l.trim();
            if let Some(h) = t.strip_prefix("### ") {
                view! { <h4 class="plano-h">{negrito(h)}</h4> }.into_any()
            } else if let Some(h) = t.strip_prefix("## ") {
                view! { <h3 class="plano-h">{negrito(h)}</h3> }.into_any()
            } else if let Some(h) = t.strip_prefix("# ") {
                view! { <h2 class="plano-h">{negrito(h)}</h2> }.into_any()
            } else if t.starts_with("- ") || t.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                view! { <p class="plano-item">{negrito(t)}</p> }.into_any()
            } else {
                view! { <p>{negrito(t)}</p> }.into_any()
            }
        })
        .collect::<Vec<_>>()
}

/// Hoje no relógio do aparelho, AAAA-MM-DD.
fn hoje() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

#[component]
pub fn TelaPlanos() -> impl IntoView {
    let tipo = RwSignal::new("eventual".to_owned());
    // o 1º da lista (25/11/2026: começava em "redes" e a lista mostrava Lógica: gerava outro componente)
    let componente = RwSignal::new(COMPONENTES[0].to_owned());
    let bimestre = RwSignal::new(4u32);
    let aula_n = RwSignal::new(1u32);
    let escola = RwSignal::new(String::new());
    let turma = RwSignal::new(String::new());
    let texto = RwSignal::new(String::new());
    let aviso = RwSignal::new(String::new());

    let gerar = move |_| {
        let c = componente.get_untracked();
        let r = match tipo.get_untracked().as_str() {
            "recuperacao" => plano_recuperacao(&c, bimestre.get_untracked(), &escola.get_untracked(), &turma.get_untracked()),
            "compensacao" => plano_compensacao(&c, bimestre.get_untracked(), &escola.get_untracked(), &turma.get_untracked()),
            _ => aula_eventual(&c, &hoje(), aula_n.get_untracked()),
        };
        match r {
            Some(t) => {
                aviso.set(String::new());
                texto.set(t);
            }
            None => {
                texto.set(String::new());
                aviso.set("Esse componente não tem aulas nesse bimestre no escopo oficial.".to_owned());
            }
        }
    };

    let opcoes_comp = COMPONENTES
        .iter()
        .map(|c| view! { <option value=*c>{nome_componente(c).unwrap_or(c).to_owned()}</option> })
        .collect::<Vec<_>>();
    let botao_tipo = move |id: &'static str, rotulo: &'static str| {
        view! {
            <button class=move || if tipo.get() == id { "chip ativo" } else { "chip" }
                on:click=move |_| { tipo.set(id.to_owned()); texto.set(String::new()); }>{rotulo}</button>
        }
    };

    view! {
        <p class="explica">"Do escopo-sequência oficial 2026, aqui mesmo e sem internet. Sem nome de aluno: quem precisa fica no Diário e nas telas do Ordoc."</p>
        <div class="chips">
            {botao_tipo("eventual", "Aula de última hora")}
            {botao_tipo("recuperacao", "Plano de recuperação")}
            {botao_tipo("compensacao", "Compensação de ausências")}
        </div>
        <div class="planos-campos">
            <label>"Componente"
                <select on:change=move |ev| componente.set(event_target_value(&ev)) prop:value=move || componente.get()>
                    {opcoes_comp}
                </select>
            </label>
            {move || if tipo.get() == "eventual" {
                view! {
                    <label>"Aula da semana"
                        <select on:change=move |ev| aula_n.set(event_target_value(&ev).parse().unwrap_or(1))>
                            <option value="1">"1ª"</option><option value="2">"2ª"</option>
                            <option value="3">"3ª"</option><option value="4">"4ª"</option>
                        </select>
                    </label>
                    <span class="dica">"A semana sai da data de hoje (confira se a turma está nela)."</span>
                }.into_any()
            } else {
                view! {
                    <label>"Bimestre"
                        <select on:change=move |ev| bimestre.set(event_target_value(&ev).parse().unwrap_or(4)) prop:value=move || bimestre.get().to_string()>
                            <option value="1">"1º"</option><option value="2">"2º"</option>
                            <option value="3">"3º"</option><option value="4">"4º"</option>
                        </select>
                    </label>
                    <label>"Escola (opcional)"
                        <input type="text" autocomplete="off" prop:value=move || escola.get() on:input=move |ev| escola.set(event_target_value(&ev)) />
                    </label>
                    <label>"Turma (opcional)"
                        <input type="text" autocomplete="off" prop:value=move || turma.get() on:input=move |ev| turma.set(event_target_value(&ev)) />
                    </label>
                }.into_any()
            }}
        </div>
        <button class="botao primario largo" on:click=gerar>"Gerar"</button>
        <p class="erro">{move || aviso.get()}</p>
        {move || (!texto.get().is_empty()).then(|| {
            let t = texto.get();
            let limpo = texto_limpo(&t);
            view! {
                <div class="chips">
                    <button class="botao" on:click=move |_| copiar(&limpo)>"Copiar o texto"</button>
                </div>
                <div class="plano-texto">{mostrar(&t)}</div>
                <p class="dica">"No PC, o mesmo texto vira .docx pelo pandoc; para a nuvem da escola, envie pelo Google Drive ou OneDrive no navegador do Ordoc."</p>
            }
        })}
    }
}
