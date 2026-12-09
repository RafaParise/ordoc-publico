//! Peças comuns do redesign (26/11/2026, `PLANO_UI_ORDOC.md`): o cartão padrão no estilo dos Aplicativos da Sala do
//! Futuro, o botão "( ? )" que guarda a explicação longa, o stepper de etapas e a pílula de estado. Só apresentação e
//! navegação: nenhuma peça lê portal nem grava nada.

use leptos::prelude::*;

use crate::Tela;

/// "( ? )": a explicação fica escondida e abre no próprio lugar (sem janela por cima, sem parede de texto no cartão).
#[component]
pub fn Ajuda(texto: &'static str) -> impl IntoView {
    let aberta = RwSignal::new(false);
    view! {
        <button class="ajuda" aria-label="O que é isto?" title="O que é isto?"
            aria-expanded=move || aberta.get().to_string()
            on:click=move |ev| { ev.stop_propagation(); aberta.update(|a| *a = !*a); }>"?"</button>
        <Show when=move || aberta.get()>
            <p class="ajuda-texto">{texto}</p>
        </Show>
    }
}

/// Selo do cartão: texto curto e cor ("verde", "amarelo", "vermelho" ou "neutro").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selo {
    pub texto: String,
    pub cor: &'static str,
}

impl Selo {
    pub fn novo(texto: impl Into<String>, cor: &'static str) -> Self {
        Selo { texto: texto.into(), cor }
    }

    /// O ícone que acompanha a cor (acessibilidade: o estado não depende só da cor).
    pub fn icone(&self) -> &'static str {
        match self.cor {
            "verde" => "✓",
            "amarelo" => "⏳",
            "vermelho" => "!",
            _ => "•",
        }
    }

    /// Selo de porcentagem com a cor da régua (vermelho < 50, amarelo < 100, verde em 100).
    pub fn pct(p: f64) -> Self {
        let cor = if p >= 99.95 {
            "verde"
        } else if p >= 50.0 {
            "amarelo"
        } else {
            "vermelho"
        };
        Selo { texto: format!("{p:.0}%"), cor }
    }
}

/// Porcentagem com o ícone da régua na frente ("⏳ 61%"): o estado nunca depende só da cor (v2, fase 8).
pub fn pct_com_icone(p: f64) -> String {
    format!("{} {p:.0}%", Selo::pct(p).icone())
}

/// Cartão padrão: cabeçalho (ícone, título curto, "( ? )", selo), uma linha de dado vivo e o rodapé de ação (abre a
/// tela do Ordoc; 🌐 abre o site original, se houver). No máximo essas três partes.
#[component]
pub fn CartaoModulo(
    icone: &'static str,
    titulo: &'static str,
    ajuda: &'static str,
    #[prop(into)] dado: Signal<String>,
    #[prop(into)] selo: Signal<Option<Selo>>,
    ir: Tela,
    acao: &'static str,
    #[prop(optional)] site: Option<&'static str>,
) -> impl IntoView {
    let navegar = use_context::<WriteSignal<Tela>>();
    let (aviso, set_aviso) = signal(String::new());
    // a explicação abre embaixo do cabeçalho, na largura do cartão (no A12 ela abria dentro da linha do título)
    let ajuda_aberta = RwSignal::new(false);
    view! {
        <article class="cartao-modulo">
            <header>
                <span class="icone" aria-hidden="true">{icone}</span>
                <h3>{titulo}</h3>
                <button class="ajuda" aria-label="O que é isto?" title="O que é isto?"
                    aria-expanded=move || ajuda_aberta.get().to_string()
                    on:click=move |_| ajuda_aberta.update(|a| *a = !*a)>"?"</button>
                // cor + ícone + texto (nunca só a cor)
                {move || selo.get().map(|s| view! { <span class=format!("selo-estado {}", s.cor)>{format!("{} {}", s.icone(), s.texto)}</span> })}
            </header>
            <Show when=move || ajuda_aberta.get()>
                <p class="ajuda-texto">{ajuda}</p>
            </Show>
            <p class="dado-vivo">{move || dado.get()}</p>
            <footer>
                <button class="botao primario" on:click=move |_| { if let Some(n) = navegar { n.set(ir); } }>{acao}</button>
                {site.map(|id| view! {
                    <button class="botao site" title="Abrir o site original" aria-label="Abrir o site original"
                        on:click=move |_| crate::abrir_portal(id, None, set_aviso)>"🌐"</button>
                })}
            </footer>
            <p class="erro">{move || aviso.get()}</p>
        </article>
    }
}

/// Estado de uma etapa do stepper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoEtapa {
    Feita,
    Atual,
    Futura,
}

impl EstadoEtapa {
    fn classe(self) -> &'static str {
        match self {
            EstadoEtapa::Feita => "feita",
            EstadoEtapa::Atual => "atual",
            EstadoEtapa::Futura => "futura",
        }
    }
}

/// A partir de quantas etapas estão feitas (em ordem), o estado de cada uma: as feitas verdes, a primeira que falta é
/// a atual (azul) e as outras ficam para depois.
pub fn estados_em_ordem(feitas: &[bool]) -> Vec<EstadoEtapa> {
    let mut achou_atual = false;
    feitas
        .iter()
        .map(|&f| {
            if f {
                EstadoEtapa::Feita
            } else if !achou_atual {
                achou_atual = true;
                EstadoEtapa::Atual
            } else {
                EstadoEtapa::Futura
            }
        })
        .collect()
}

/// Stepper: [1] → [2] → … com a etapa feita em verde (✓), a atual em azul e as futuras apagadas.
#[component]
pub fn Etapas(itens: Vec<(String, EstadoEtapa)>) -> impl IntoView {
    let n = itens.len();
    let passos = itens
        .into_iter()
        .enumerate()
        .map(|(i, (nome, estado))| {
            let marca = if estado == EstadoEtapa::Feita { "✓".to_owned() } else { (i + 1).to_string() };
            view! {
                <li class=format!("etapa {}", estado.classe())>
                    <span class="etapa-num">{marca}</span>
                    <span class="etapa-nome">{nome}</span>
                </li>
                {(i + 1 < n).then(|| view! { <li class="etapa-seta" aria-hidden="true">"→"</li> })}
            }
        })
        .collect::<Vec<_>>();
    view! { <ol class="etapas">{passos}</ol> }
}

/// Pílula de estado (ícone, texto e cor), para a barra de cima. Em tela estreita fica só o ícone; o texto vai no title.
#[component]
pub fn PilulaEstado(
    #[prop(into)] icone: Signal<String>,
    #[prop(into)] texto: Signal<String>,
    #[prop(into)] cor: Signal<String>,
) -> impl IntoView {
    view! {
        <span class=move || format!("pilula-estado {}", cor.get()) title=move || texto.get() role="status">
            <span aria-hidden="true">{move || icone.get()}</span>
            <span class="pilula-texto">{move || texto.get()}</span>
        </span>
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn etapas_feitas_verdes_primeira_que_falta_e_a_atual() {
        use EstadoEtapa::*;
        assert_eq!(estados_em_ordem(&[true, true, false, false, false]), vec![Feita, Feita, Atual, Futura, Futura]);
        assert_eq!(estados_em_ordem(&[false, true, false]), vec![Atual, Feita, Futura], "feita fora de ordem continua verde");
        assert_eq!(estados_em_ordem(&[true, true]), vec![Feita, Feita]);
    }

    #[test]
    fn selo_de_porcentagem_segue_a_regua() {
        assert_eq!(Selo::pct(100.0).cor, "verde");
        assert_eq!(Selo::pct(61.0), Selo { texto: "61%".into(), cor: "amarelo" });
        assert_eq!(Selo::pct(14.0).cor, "vermelho");
        assert_eq!(pct_com_icone(100.0), "✓ 100%");
        assert_eq!(pct_com_icone(61.0), "⏳ 61%");
        assert_eq!(pct_com_icone(0.0), "! 0%");
    }
}
