//! Assistente de preenchimento na tela: para um modelo de texto com [MARCADORES] (réplica, chamado, e-mail), pede
//! só os campos que faltam, cada um com o controle certo (calendário para data, teclado numérico para protocolo,
//! botões para escolha), já preenchido com o que o Ordoc sabe. O texto do modelo é atualizado na hora; marcador sem
//! valor fica como está, para o professor ver o que falta. Os campos vêm de `ordoc_ia::preenchimento` (back);
//! marcadores de aluno nunca aparecem aqui (o aparelho preenche no fim, regra 7).

use std::collections::BTreeMap;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

use crate::ponte::chamar;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Campo {
    chave: String,
    rotulo: String,
    tipo: serde_json::Value,
    #[serde(default)]
    ajuda: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Formulario {
    campos: Vec<Campo>,
}

fn tipo_de(c: &Campo) -> String {
    c.tipo.get("tipo").and_then(|t| t.as_str()).unwrap_or("texto").to_owned()
}

fn opcoes_de(c: &Campo) -> Vec<String> {
    c.tipo
        .get("opcoes")
        .and_then(|o| o.as_array())
        .map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

/// "2026-11-19" -> "19/11/2026"; o resto fica como veio.
pub fn data_br(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() == 3 && p[0].len() == 4 {
        format!("{}/{}/{}", p[2], p[1], p[0])
    } else {
        iso.to_owned()
    }
}

/// "19/11/2026" (ou o começo de "19/11/2026 10:00") -> "2026-11-19", para o calendário; senão vazio.
pub fn data_iso(br: &str) -> String {
    let d = br.split_whitespace().next().unwrap_or_default();
    let p: Vec<&str> = d.split('/').collect();
    if p.len() == 3 && p[2].len() == 4 && p[0].len() == 2 && p[1].len() == 2 {
        format!("{}-{}-{}", p[2], p[1], p[0])
    } else {
        String::new()
    }
}

/// Troca cada `[CHAVE]` com valor pelo valor (data no formato brasileiro); marcador sem valor fica.
pub fn aplicar(modelo: &str, valores: &BTreeMap<String, String>, datas: &[String]) -> String {
    let mut t = modelo.to_owned();
    for (k, v) in valores {
        let v = v.trim();
        if v.is_empty() {
            continue;
        }
        let v = if datas.contains(k) { data_br(v) } else { v.to_owned() };
        t = t.replace(&format!("[{k}]"), &v);
    }
    t
}

#[derive(Serialize)]
struct Args {
    modelo: String,
}

/// `conhecidos`: (CHAVE, valor) que o Ordoc já sabe (protocolo do pedido, data da resposta...).
#[component]
pub fn PreencherModelo(modelo: String, conhecidos: Vec<(String, String)>, set_texto: WriteSignal<String>) -> impl IntoView {
    let campos = RwSignal::new(Vec::<Campo>::new());
    let valores = RwSignal::new(conhecidos.into_iter().collect::<BTreeMap<String, String>>());
    let datas = RwSignal::new(Vec::<String>::new());
    let base = modelo.clone();
    // try_*: a leitura dos campos pode terminar com o cartão já fechado (ver tarefas::Rodando)
    let atualizar = move || {
        let d = datas.try_get_untracked().unwrap_or_default();
        if let Some(t) = valores.try_with_untracked(|v| aplicar(&base, v, &d)) {
            set_texto.set(t);
        }
    };
    let atualizar2 = atualizar.clone();
    spawn_local(async move {
        if let Ok(f) = chamar::<Formulario>("preenchimento_campos", Args { modelo }).await {
            let ds: Vec<String> = f.campos.iter().filter(|c| tipo_de(c) == "data").map(|c| c.chave.clone()).collect();
            // valor conhecido de data vem como "dd/mm/aaaa": guardado em ISO para o calendário
            valores.update(|v| {
                for k in &ds {
                    if let Some(x) = v.get_mut(k) {
                        let iso = data_iso(x);
                        if !iso.is_empty() {
                            *x = iso;
                        }
                    }
                }
            });
            datas.set(ds);
            campos.set(f.campos);
            atualizar2();
        }
    });
    let faltam = move || {
        campos.with(|cs| valores.with(|v| cs.iter().filter(|c| v.get(&c.chave).is_none_or(|x| x.trim().is_empty())).count()))
    };
    let campo_view = move |c: Campo| {
        let chave = c.chave.clone();
        let valor = {
            let chave = chave.clone();
            move || valores.with(|v| v.get(&chave).cloned().unwrap_or_default())
        };
        let mudar = {
            let chave = chave.clone();
            let atualizar = atualizar.clone();
            move |novo: String| {
                let chave = chave.clone();
                valores.update(|v| {
                    v.insert(chave, novo);
                });
                atualizar();
            }
        };
        let rotulo = if c.ajuda.is_empty() { c.rotulo.clone() } else { format!("{} ({})", c.rotulo, c.ajuda) };
        let controle = match tipo_de(&c).as_str() {
            "data" => {
                let mudar = mudar.clone();
                view! { <input type="date" prop:value=valor on:change=move |ev| mudar(event_target_value(&ev))/> }.into_any()
            }
            "protocolo" | "numero" => {
                let mudar = mudar.clone();
                view! { <input type="text" inputmode="numeric" prop:value=valor on:input=move |ev| mudar(event_target_value(&ev))/> }.into_any()
            }
            "texto_longo" => {
                let mudar = mudar.clone();
                view! { <textarea rows="3" prop:value=valor on:input=move |ev| mudar(event_target_value(&ev))></textarea> }.into_any()
            }
            t @ ("escolha" | "sim_nao") => {
                let ops = if t == "sim_nao" { vec!["sim".to_owned(), "não".to_owned()] } else { opcoes_de(&c) };
                let chips = ops
                    .into_iter()
                    .map(|o| {
                        let mudar = mudar.clone();
                        let o2 = o.clone();
                        let valor = valor.clone();
                        let o3 = o.clone();
                        view! { <button class="chip" class:sel=move || valor() == o3 on:click=move |_| mudar(o2.clone())>{o}</button> }
                    })
                    .collect_view();
                view! { <div class="chips">{chips}</div> }.into_any()
            }
            _ => {
                let mudar = mudar.clone();
                view! { <input type="text" prop:value=valor on:input=move |ev| mudar(event_target_value(&ev))/> }.into_any()
            }
        };
        view! { <label class="campo-preencher"><span>{rotulo}</span>{controle}</label> }
    };
    view! {
        {move || (!campos.with(Vec::is_empty)).then(|| view! {
            <details class="preencher" open=true>
                <summary>{move || match faltam() {
                    0 => "Marcadores preenchidos".to_owned(),
                    n => format!("Preencher os marcadores (faltam {n})"),
                }}</summary>
                <div class="relatorio-form">{campos.get().into_iter().map(campo_view.clone()).collect_view()}</div>
            </details>
        })}
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn aplica_so_o_que_tem_valor_e_data_em_formato_brasileiro() {
        let mut v = BTreeMap::new();
        v.insert("PROTOCOLO".to_owned(), "2026111419084616".to_owned());
        v.insert("DATA_RESPOSTA".to_owned(), "2026-11-18".to_owned());
        v.insert("ESCOLA".to_owned(), "  ".to_owned());
        let t = aplicar("Protocolo [PROTOCOLO], resposta de [DATA_RESPOSTA], escola [ESCOLA].", &v, &["DATA_RESPOSTA".to_owned()]);
        assert_eq!(t, "Protocolo 2026111419084616, resposta de 18/11/2026, escola [ESCOLA].");
    }

    #[test]
    fn datas_vao_e_voltam() {
        assert_eq!(data_iso("18/11/2026 10:30"), "2026-11-18");
        assert_eq!(data_iso("ontem"), "");
        assert_eq!(data_br("2026-11-18"), "18/11/2026");
    }
}
