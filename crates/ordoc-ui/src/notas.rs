//! Tela "Notas e frequência" (20/11/2026): as faltas por NÚMERO da chamada, por turma e componente (Res. SE 62/2019,
//! art. 5º), das chamadas que o Diário já leu neste aparelho. A situação vem do núcleo pela regra da lei (presença
//! mínima de 75%, LDB art. 24, VI; atenção abaixo de 80%). Nada de nome nem RA na tela (pode ser tela
//! compartilhada): o professor cruza o número com a lista da turma. Nenhuma requisição ao portal.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

use crate::ponte::chamar;

#[derive(Serialize)]
struct Nada {}

/// Situação pela regra da lei, calculada no núcleo (`RiscoFrequencia`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Nivel {
    /// Abaixo de 75% de presença.
    Retencao,
    /// De 75% a menos de 80%.
    Atencao,
    Ok,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct NumeroFrequencia {
    pub numero: u32,
    pub faltas: u32,
    pub aulas: u32,
    pub presenca: u32,
    pub pode_faltar: u32,
    pub risco: Nivel,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct FrequenciaDaTurma {
    pub turma: String,
    #[serde(default)]
    pub disciplina: String,
    pub aulas: u32,
    pub primeira_data: String,
    pub ultima_data: String,
    pub numeros: Vec<NumeroFrequencia>,
}

/// "3 faltas em 20 aulas (85% de presença) · pode faltar mais 2".
pub(crate) fn texto_faltas(f: &NumeroFrequencia) -> String {
    let resto = match (f.risco, f.pode_faltar) {
        (Nivel::Retencao, _) => " · abaixo do mínimo".to_owned(),
        (_, 0) => " · no limite".to_owned(),
        (_, n) => format!(" · pode faltar mais {n}"),
    };
    format!("{} falta(s) em {} aula(s) ({}% de presença){resto}", f.faltas, f.aulas, f.presenca)
}

fn data_curta(d: &str) -> String {
    match (d.get(8..10), d.get(5..7)) {
        (Some(dia), Some(mes)) => format!("{dia}/{mes}"),
        _ => d.to_owned(),
    }
}

#[component]
pub fn TelaNotas() -> impl IntoView {
    let dados = RwSignal::new(None::<Result<Vec<FrequenciaDaTurma>, String>>);
    let carregar = move || {
        spawn_local(async move {
            let _ = dados.try_set(Some(chamar::<Vec<FrequenciaDaTurma>>("frequencia_turmas", Nada {}).await));
        });
    };
    carregar();
    let conteudo = move || match dados.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) if v.is_empty() => view! {
            <article class="item">
                <p>"Ainda não há chamadas lidas neste aparelho."</p>
                <p class="dica">"Abra o Diário de um dia: cada chamada que o app conferir entra aqui sozinha, sem "
                    "acesso a mais ao portal."</p>
            </article>
        }
        .into_any(),
        Some(Ok(v)) => v
            .into_iter()
            .map(|t| {
                let retencao = t.numeros.iter().filter(|f| f.risco == Nivel::Retencao).count();
                let atencao = t.numeros.iter().filter(|f| f.risco == Nivel::Atencao).count();
                let linhas = t
                    .numeros
                    .iter()
                    .map(|f| {
                        let classe = match f.risco {
                            Nivel::Retencao => "risco-critico",
                            Nivel::Atencao => "risco-atencao",
                            Nivel::Ok => "",
                        };
                        view! {
                            <li class=classe>
                                <span class="mono">{format!("nº {}", f.numero)}</span>" — "{texto_faltas(f)}
                            </li>
                        }
                    })
                    .collect_view();
                let titulo = if t.disciplina.is_empty() { t.turma.clone() } else { format!("{} · {}", t.turma, t.disciplina) };
                view! {
                    <article class="item">
                        <header>
                            <h3>{titulo}</h3>
                            <span class="mono meta">{format!("{} aula(s) lidas, de {} a {}", t.aulas, data_curta(&t.primeira_data), data_curta(&t.ultima_data))}</span>
                        </header>
                        <p>
                            <b>{retencao}</b>" abaixo de 75% de presença · "
                            <b>{atencao}</b>" em atenção (abaixo de 80%) · "
                            {format!("{} com alguma falta", t.numeros.len())}
                        </p>
                        {(!t.numeros.is_empty()).then(|| view! { <ul class="marcos">{linhas}</ul> })}
                    </article>
                }
            })
            .collect_view()
            .into_any(),
    };
    view! {
        // o fechamento primeiro: é o que o professor procura nesta época (25/11/2026, conferido no A12)
        <crate::fechamento::FechamentoBimestre/>
        <section>
            <h2>"Notas e frequência"</h2>
            <p class="dica">"Faltas por número da chamada em cada turma e componente, nas aulas que o Diário já leu neste "
                "aparelho. Mínimo de 75% de presença (LDB, art. 24, VI); atenção abaixo de 80%. Com poucas aulas lidas a "
                "porcentagem muda muito: a frequência oficial do bimestre é a do Diário de Classe. Sem nomes: confira o "
                "número na lista da turma."</p>
            <button class="botao" on:click=move |_| carregar()>"Atualizar"</button>
            {conteudo}
        </section>
        <crate::relatorio_turmas::RelatorioTurmas/>
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_a_situacao_do_nucleo_e_descreve() {
        let v: NumeroFrequencia = serde_json::from_value(serde_json::json!({
            "numero": 3, "faltas": 3, "aulas": 20, "presenca": 85, "pode_faltar": 2, "risco": "OK"
        }))
        .unwrap();
        assert_eq!(texto_faltas(&v), "3 falta(s) em 20 aula(s) (85% de presença) · pode faltar mais 2");
        let r = NumeroFrequencia { risco: Nivel::Retencao, presenca: 70, faltas: 6, pode_faltar: 0, ..v.clone() };
        assert_eq!(texto_faltas(&r), "6 falta(s) em 20 aula(s) (70% de presença) · abaixo do mínimo");
        let a = NumeroFrequencia { risco: Nivel::Atencao, presenca: 75, faltas: 5, pode_faltar: 0, ..v };
        assert!(texto_faltas(&a).ends_with("no limite"));
        assert!(serde_json::from_value::<Nivel>(serde_json::json!("RETENCAO")).unwrap() == Nivel::Retencao);
        assert_eq!(data_curta("2026-11-20"), "20/11");
    }
}
