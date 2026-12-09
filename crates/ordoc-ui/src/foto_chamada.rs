//! Foto do caderno de chamada da AOE (pedido do Rafael, 28/11/2026): o professor aproxima a foto, risca com o lápis a
//! área da chamada (os nomes e a coluna do dia) e o Ordoc lê o texto dessa área NO APARELHO (ML Kit do Android, sem
//! internet) e casa linha a linha com a lista da turma. Nada é marcado sem o professor ver: o resultado vira marcas C/F
//! na lista, quem não foi reconhecido fica sem marca (o "Guardar" só libera com todos marcados) e nada vai ao Diário
//! sem o "Enviar" e o "Sim". A foto e o texto ficam só na memória da tela (nunca em disco, log, rede ou IA).

use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

use crate::diario::{casar_lista, norm_nome};
use crate::ponte::chamar;

/// Uma palavra lida na área marcada (pixels da imagem enviada ao leitor).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PalavraT {
    pub t: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// O que a foto disse, já casado com a turma (números de chamada).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResultadoFoto {
    pub faltas: Vec<String>,
    pub presentes: Vec<String>,
    /// Linhas da foto com nome que não casou com ninguém da turma (só para o professor ver, na tela).
    pub nao_reconhecidas: Vec<String>,
    /// Alunos reconhecidos sem decisão segura (marca confusa, duas marcas na linha ou o mesmo aluno em duas linhas):
    /// ficam sem marca para o professor marcar à mão.
    pub duvidas: Vec<String>,
    /// Colunas com marca na área lida. Mais de uma = pegou outros dias: nada é marcado.
    pub colunas: usize,
    pub linhas: usize,
}

/// Como o caderno marca: o que é FALTA e se quem veio fica em branco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Legenda {
    /// true = "F" conta como falta.
    pub f: bool,
    /// true = "X" conta como falta.
    pub x: bool,
    /// true = linha do aluno sem marca de falta = veio. false = só P/C/• contam como presença.
    pub branco_e_presenca: bool,
}

impl Default for Legenda {
    fn default() -> Self {
        Legenda { f: true, x: true, branco_e_presenca: true }
    }
}

fn altura_mediana(palavras: &[PalavraT]) -> i32 {
    let mut alturas: Vec<i32> = palavras.iter().map(|w| w.h).filter(|h| *h > 0).collect();
    alturas.sort_unstable();
    alturas.get(alturas.len() / 2).copied().unwrap_or(10).max(1)
}

fn centro(w: &PalavraT) -> (f64, f64) {
    (f64::from(w.x) + f64::from(w.w) / 2.0, f64::from(w.y) + f64::from(w.h) / 2.0)
}

/// Inclinação da foto (dy/dx): mediana entre cada palavra e a vizinha logo à direita na mesma linha. Foto torta
/// jogava o F da coluna do dia na linha de cima ou de baixo (revisão de 28/11/2026).
fn inclinacao(v: &[&PalavraT], hm: f64) -> f64 {
    let mut s: Vec<f64> = Vec::new();
    for a in v {
        let (ax, ay) = centro(a);
        let viz = v
            .iter()
            .map(|b| centro(b))
            .filter(|(bx, by)| *bx - ax >= hm / 2.0 && *bx - ax <= hm * 8.0 && (*by - ay).abs() <= hm * 0.8)
            .min_by(|p, q| p.0.total_cmp(&q.0));
        if let Some((bx, by)) = viz {
            s.push((by - ay) / (bx - ax));
        }
    }
    if s.len() < 3 {
        return 0.0;
    }
    s.sort_by(f64::total_cmp);
    s[s.len() / 2].clamp(-0.3, 0.3)
}

/// Junta as palavras em linhas da tabela (mesma altura na foto, já sem a inclinação), da esquerda para a direita.
pub fn linhas_da_foto(palavras: &[PalavraT]) -> Vec<Vec<PalavraT>> {
    let mut v: Vec<&PalavraT> = palavras.iter().filter(|w| !w.t.trim().is_empty() && w.h > 0).collect();
    if v.is_empty() {
        return Vec::new();
    }
    let hm = f64::from(altura_mediana(palavras));
    let k = inclinacao(&v, hm);
    let reta = |w: &PalavraT| {
        let (x, y) = centro(w);
        y - k * x
    };
    v.sort_by(|a, b| reta(a).total_cmp(&reta(b)));
    let mut linhas: Vec<(f64, Vec<PalavraT>)> = Vec::new();
    for w in v {
        let yc = reta(w);
        match linhas.last_mut() {
            Some((c, l)) if (yc - *c).abs() <= hm * 0.6 => {
                l.push(w.clone());
                let n = l.len() as f64;
                *c = (*c * (n - 1.0) + yc) / n;
            }
            _ => linhas.push((yc, vec![w.clone()])),
        }
    }
    linhas
        .into_iter()
        .map(|(_, mut l)| {
            l.sort_by_key(|w| w.x);
            l
        })
        .collect()
}

/// A marca escrita na coluna do dia, sem pontuação e em maiúsculas ("f." -> "F", "•" -> "•").
fn marca_limpa(t: &str) -> String {
    t.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '•' | '·' | '.' | '/' | '|' | '✓' | '√'))
        .collect::<String>()
        .to_uppercase()
}

fn eh_falta(m: &str, l: Legenda) -> bool {
    (l.f && (m == "F" || m == "FA" || m == "FALTA" || m == "FALTOU")) || (l.x && m == "X")
}

fn eh_presenca(m: &str) -> bool {
    matches!(m, "P" | "C" | "•" | "·" | "." | "/" | "|" | "✓" | "√" | "V" | "PR")
}

/// A marca como o caderno escreve, sem o ponto final ("F." -> "F"; "." sozinho continua ".").
fn chave_marca(t: &str) -> String {
    let m = marca_limpa(t);
    if m.chars().count() > 1 {
        m.trim_end_matches('.').to_owned()
    } else {
        m
    }
}

/// Marca de chamada conhecida (falta ou presença), qualquer que seja a legenda: nunca entra no nome do aluno.
fn eh_marca_conhecida(m: &str) -> bool {
    matches!(m, "F" | "FA" | "FALTA" | "FALTOU" | "X") || eh_presenca(m)
}

fn letras(t: &str) -> usize {
    t.chars().filter(|c| c.is_alphabetic()).count()
}

fn numero_de(t: &str) -> Option<String> {
    let t = t.trim().trim_end_matches(['.', '-', ')', 'º', '°']);
    (!t.is_empty() && t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()))
        .then(|| t.trim_start_matches('0').to_owned())
        .filter(|t| !t.is_empty())
}

/// O nome lido tem pelo menos uma palavra (3+ letras) do nome da turma: o número de chamada só vale assim.
fn nomes_compativeis(lido: &str, da_turma: &str) -> bool {
    let t = norm_nome(da_turma);
    let tw: Vec<&str> = t.split(' ').collect();
    norm_nome(lido).split(' ').filter(|w| w.len() >= 3).any(|w| tw.contains(&w))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decisao {
    Falta,
    Presenca,
    Branco,
    Duvida,
}

/// Casa as linhas lidas na foto com a turma (números e nomes do Diário) e diz quem faltou e quem veio.
/// Uma linha = [número] nome ... [marca do dia]. O nome é o bloco de palavras JUNTAS; a marca é o que vem depois de um
/// espaço (outra coluna): a inicial do sobrenome ("ANA F.") encostada no nome não vira falta, e "FA", "FALTA" ou "PR"
/// nunca viram parte do nome. Revisão de 28/11/2026: o número só vale com o nome compatível; aluno lido em duas linhas,
/// linha com duas marcas e área com mais de uma coluna de marcas ficam SEM marca (o professor decide).
pub fn chamada_da_foto(palavras: &[PalavraT], turma: &[(String, String)], legenda: Legenda) -> ResultadoFoto {
    let mut r = ResultadoFoto::default();
    let hm = altura_mediana(palavras);
    let eh_nome = |w: &PalavraT| letras(&w.t) >= 2 && !eh_marca_conhecida(&chave_marca(&w.t));
    let mut lidas: Vec<(String, Decisao)> = Vec::new();
    let mut xs_marcas: Vec<i32> = Vec::new();
    for l in &linhas_da_foto(palavras) {
        let Some(ini) = l.iter().position(eh_nome) else { continue };
        r.linhas += 1;
        let numero = l[..ini].iter().rev().find_map(|w| numero_de(&w.t));
        // o bloco do nome: palavras juntas (até 2 alturas de letra de espaço), parando numa marca de 2+ letras
        let mut fim = ini;
        while let Some(w) = l.get(fim + 1) {
            let espaco = w.x - (l[fim].x + l[fim].w);
            if espaco > hm * 2 || (letras(&w.t) >= 2 && eh_marca_conhecida(&chave_marca(&w.t))) {
                break;
            }
            fim += 1;
        }
        let nome = l[ini..=fim].iter().filter(|w| eh_nome(w)).map(|w| w.t.clone()).collect::<Vec<_>>().join(" ");
        let depois: Vec<(String, i32)> =
            l[fim + 1..].iter().map(|w| (chave_marca(&w.t), w.x + w.w / 2)).filter(|(m, _)| !m.is_empty()).collect();
        let conhecidas: Vec<&(String, i32)> = depois.iter().filter(|(m, _)| eh_marca_conhecida(m)).collect();
        xs_marcas.extend(conhecidas.iter().map(|(_, x)| *x));
        let decisao = if conhecidas.len() < depois.len() {
            Decisao::Duvida // texto que não é marca na coluna (outra coluna, data, rabisco): não adivinha
        } else if conhecidas.is_empty() {
            Decisao::Branco
        } else {
            let (x0, x1) = conhecidas.iter().fold((i32::MAX, i32::MIN), |(a, b), (_, x)| (a.min(*x), b.max(*x)));
            if x1 - x0 > hm {
                Decisao::Duvida // duas marcas em lugares diferentes da linha
            } else if conhecidas.iter().all(|(m, _)| eh_falta(m, legenda)) {
                Decisao::Falta
            } else if conhecidas.iter().all(|(m, _)| eh_presenca(m)) {
                Decisao::Presenca
            } else {
                Decisao::Duvida
            }
        };
        // o aluno: pelo número de chamada COM o nome compatível; sem número, pelo nome (2+ palavras)
        let por_numero = numero.and_then(|n| turma.iter().find(|(t, _)| t.trim_start_matches('0') == n.as_str()));
        let aluno = match por_numero {
            Some((num, nome_t)) => nomes_compativeis(&nome, nome_t).then(|| num.clone()),
            None if norm_nome(&nome).split(' ').filter(|w| w.len() >= 2).count() >= 2 => {
                let (achados, _) = casar_lista(turma, &[norm_nome(&nome)], &[]);
                (achados.len() == 1).then(|| achados[0].clone())
            }
            None => None,
        };
        match aluno {
            Some(a) => lidas.push((a, decisao)),
            None if !norm_nome(&nome).is_empty() => r.nao_reconhecidas.push(nome),
            None => {}
        }
    }
    // colunas com marca na área: mais de uma = a área pegou outros dias; nada é marcado
    xs_marcas.sort_unstable();
    r.colunas = usize::from(!xs_marcas.is_empty()) + xs_marcas.windows(2).filter(|w| w[1] - w[0] > hm * 2).count();
    if r.colunas > 1 {
        return r;
    }
    for (aluno, d) in &lidas {
        if lidas.iter().filter(|(b, _)| b == aluno).count() > 1 {
            if !r.duvidas.contains(aluno) {
                r.duvidas.push(aluno.clone());
            }
            continue;
        }
        match d {
            Decisao::Falta => r.faltas.push(aluno.clone()),
            Decisao::Presenca => r.presentes.push(aluno.clone()),
            Decisao::Branco if legenda.branco_e_presenca => r.presentes.push(aluno.clone()),
            Decisao::Branco => {}
            Decisao::Duvida => r.duvidas.push(aluno.clone()),
        }
    }
    r
}

#[derive(Serialize)]
struct ArgsImagem {
    imagem: String,
}

/// Tela inteira por cima: a foto, o lápis, aproximar/mover, salvar a foto marcada e ler a chamada da área marcada.
#[component]
pub fn EditorFoto(
    url: String,
    turma: Vec<(String, String)>,
    ao_aplicar: Callback<ResultadoFoto>,
    fechar: Callback<()>,
) -> impl IntoView {
    let tela: NodeRef<html::Canvas> = NodeRef::new();
    let imagem = StoredValue::new_local(None::<web_sys::HtmlImageElement>);
    let escala = RwSignal::new(1.0f64);
    let desloc = RwSignal::new((0.0f64, 0.0f64));
    let tracos: RwSignal<Vec<Vec<(f64, f64)>>> = RwSignal::new(Vec::new());
    let lapis = RwSignal::new(true);
    let apertado = StoredValue::new(None::<(f64, f64)>);
    let legenda = RwSignal::new(Legenda::default());
    let aviso = RwSignal::new(String::new());
    let lendo = RwSignal::new(false);
    let turma = StoredValue::new(turma);

    let contexto = move || -> Option<(web_sys::HtmlCanvasElement, web_sys::CanvasRenderingContext2d)> {
        let c = tela.get_untracked()?;
        let c: web_sys::HtmlCanvasElement = c.unchecked_into();
        let ctx = c.get_context("2d").ok()??.dyn_into::<web_sys::CanvasRenderingContext2d>().ok()?;
        Some((c, ctx))
    };
    let dpr = move || window().device_pixel_ratio().max(1.0);
    let desenhar = move || {
        let Some((c, ctx)) = contexto() else { return };
        let (w, h) = (f64::from(c.client_width()), f64::from(c.client_height()));
        let k = dpr();
        if c.width() != (w * k) as u32 || c.height() != (h * k) as u32 {
            c.set_width((w * k) as u32);
            c.set_height((h * k) as u32);
        }
        let _ = ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        ctx.clear_rect(0.0, 0.0, w * k, h * k);
        let s = escala.get_untracked();
        let (ox, oy) = desloc.get_untracked();
        let _ = ctx.set_transform(k * s, 0.0, 0.0, k * s, k * ox, k * oy);
        imagem.with_value(|i| {
            if let Some(i) = i {
                let _ = ctx.draw_image_with_html_image_element(i, 0.0, 0.0);
                let largura = f64::from(i.natural_width()).max(1.0);
                ctx.set_line_width((largura / 120.0).max(4.0));
            }
        });
        ctx.set_stroke_style_str("rgba(220,38,38,0.85)");
        ctx.set_line_cap("round");
        ctx.set_line_join("round");
        tracos.with_untracked(|t| {
            for traco in t {
                ctx.begin_path();
                for (n, (x, y)) in traco.iter().enumerate() {
                    if n == 0 {
                        ctx.move_to(*x, *y);
                    } else {
                        ctx.line_to(*x, *y);
                    }
                }
                ctx.stroke();
            }
        });
    };
    // cabe a foto inteira na largura da tela
    let ajustar = move || {
        let Some((c, _)) = contexto() else { return };
        let largura = imagem.with_value(|i| i.as_ref().map_or(1.0, |i| f64::from(i.natural_width()).max(1.0)));
        escala.set(f64::from(c.client_width()) / largura);
        desloc.set((0.0, 0.0));
        desenhar();
    };
    // carrega a foto (endereço blob: local, da própria tela). Fechar o editor antes de a foto carregar não pode rodar o
    // onload sobre sinais já descartados: `vivo` cai no on_cleanup e o onload sai em silêncio.
    let vivo = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    {
        let vivo = vivo.clone();
        on_cleanup(move || vivo.store(false, std::sync::atomic::Ordering::SeqCst));
    }
    Effect::new(move |_| {
        if tela.get().is_none() {
            return;
        }
        let Ok(img) = web_sys::HtmlImageElement::new() else { return };
        let vivo = vivo.clone();
        let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            if vivo.load(std::sync::atomic::Ordering::SeqCst) {
                ajustar();
            }
        });
        img.set_onload(Some(cb.as_ref().unchecked_ref()));
        cb.forget();
        img.set_src(&url);
        imagem.set_value(Some(img));
    });

    let ponto = move |ev: &web_sys::PointerEvent| (f64::from(ev.offset_x()), f64::from(ev.offset_y()));
    let para_imagem = move |(px, py): (f64, f64)| {
        let s = escala.get_untracked();
        let (ox, oy) = desloc.get_untracked();
        ((px - ox) / s, (py - oy) / s)
    };
    let ao_apertar = move |ev: web_sys::PointerEvent| {
        ev.prevent_default();
        if let Some(c) = tela.get_untracked() {
            let el: &web_sys::Element = c.unchecked_ref();
            let _ = el.set_pointer_capture(ev.pointer_id());
        }
        let p = ponto(&ev);
        apertado.set_value(Some(p));
        if lapis.get_untracked() {
            tracos.update(|t| t.push(vec![para_imagem(p)]));
            desenhar();
        }
    };
    let ao_mover = move |ev: web_sys::PointerEvent| {
        let Some(antes) = apertado.get_value() else { return };
        let p = ponto(&ev);
        if lapis.get_untracked() {
            tracos.update(|t| {
                if let Some(u) = t.last_mut() {
                    u.push(para_imagem(p));
                }
            });
        } else {
            desloc.update(|(x, y)| {
                *x += p.0 - antes.0;
                *y += p.1 - antes.1;
            });
        }
        apertado.set_value(Some(p));
        desenhar();
    };
    let ao_soltar = move |_ev: web_sys::PointerEvent| apertado.set_value(None);
    let zoom = move |f: f64| {
        let Some((c, _)) = contexto() else { return };
        let (cx, cy) = (f64::from(c.client_width()) / 2.0, f64::from(c.client_height()) / 2.0);
        let s = escala.get_untracked();
        let nova = (s * f).clamp(0.05, 20.0);
        let f = nova / s;
        escala.set(nova);
        desloc.update(|(x, y)| {
            *x = cx - (cx - *x) * f;
            *y = cy - (cy - *y) * f;
        });
        desenhar();
    };

    // cada traço vira um retângulo (com uma folga da grossura do lápis): o leitor só vê o que está DENTRO deles, então
    // um traço nos nomes e outro na coluna do dia deixam de fora as colunas dos outros dias (revisão de 28/11/2026)
    let caixas = move || -> Vec<(f64, f64, f64, f64)> {
        let Some((iw, ih)) = imagem.with_value(|i| i.as_ref().map(|i| (f64::from(i.natural_width()), f64::from(i.natural_height())))) else {
            return Vec::new();
        };
        let folga = (iw / 120.0).max(4.0) * 1.5;
        tracos.with_untracked(|t| {
            t.iter()
                .filter(|traco| !traco.is_empty())
                .map(|traco| {
                    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                    for (x, y) in traco {
                        x0 = x0.min(*x);
                        y0 = y0.min(*y);
                        x1 = x1.max(*x);
                        y1 = y1.max(*y);
                    }
                    let (x0, y0) = ((x0 - folga).max(0.0), (y0 - folga).max(0.0));
                    let (x1, y1) = ((x1 + folga).min(iw), (y1 + folga).min(ih));
                    (x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
                })
                .collect()
        })
    };
    // a imagem (com ou sem os traços) num canvas fora da tela, em JPEG base64; `so_dentro` = só o que está dentro das
    // caixas dos traços aparece (o resto fica branco)
    let jpeg = move |com_tracos: bool, recorte: Option<(f64, f64, f64, f64)>, so_dentro: Vec<(f64, f64, f64, f64)>| -> Option<String> {
        let doc = document();
        let c: web_sys::HtmlCanvasElement = doc.create_element("canvas").ok()?.dyn_into().ok()?;
        let ctx = c.get_context("2d").ok()??.dyn_into::<web_sys::CanvasRenderingContext2d>().ok()?;
        let r = imagem.with_value(|i| {
            let i = i.as_ref()?;
            let (iw, ih) = (f64::from(i.natural_width()), f64::from(i.natural_height()));
            let (sx, sy, sw, sh) = recorte.unwrap_or((0.0, 0.0, iw, ih));
            // o leitor lê melhor letras grandes: área pequena é ampliada (até 2400 px no lado maior)
            let fator = (2400.0 / sw.max(sh)).min(3.0).max(0.2);
            let (dw, dh) = ((sw * fator).round(), (sh * fator).round());
            c.set_width(dw as u32);
            c.set_height(dh as u32);
            if !so_dentro.is_empty() {
                ctx.set_fill_style_str("#ffffff");
                ctx.fill_rect(0.0, 0.0, dw, dh);
                ctx.save();
                ctx.begin_path();
                for (x, y, w, h) in &so_dentro {
                    ctx.rect((x - sx) * fator, (y - sy) * fator, w * fator, h * fator);
                }
                ctx.clip();
            }
            let ok = ctx.draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(i, sx, sy, sw, sh, 0.0, 0.0, dw, dh);
            if !so_dentro.is_empty() {
                ctx.restore();
            }
            ok.ok()?;
            Some((fator, sx, sy, iw))
        })?;
        if com_tracos {
            let (fator, sx, sy, iw) = r;
            ctx.set_stroke_style_str("rgba(220,38,38,0.85)");
            ctx.set_line_width((iw / 120.0).max(4.0) * fator);
            ctx.set_line_cap("round");
            tracos.with_untracked(|t| {
                for traco in t {
                    ctx.begin_path();
                    for (n, (x, y)) in traco.iter().enumerate() {
                        let (x, y) = ((x - sx) * fator, (y - sy) * fator);
                        if n == 0 {
                            ctx.move_to(x, y);
                        } else {
                            ctx.line_to(x, y);
                        }
                    }
                    ctx.stroke();
                }
            });
        }
        let url = c.to_data_url_with_type_and_encoder_options("image/jpeg", &wasm_bindgen::JsValue::from_f64(0.92)).ok()?;
        url.split_once(',').map(|(_, b)| b.to_owned())
    };
    // a área marcada: o retângulo que junta as caixas dos traços; sem traço, a foto inteira
    let area = move |cx: &[(f64, f64, f64, f64)]| -> Option<(f64, f64, f64, f64)> {
        let x0 = cx.iter().map(|c| c.0).fold(f64::MAX, f64::min);
        let y0 = cx.iter().map(|c| c.1).fold(f64::MAX, f64::min);
        let x1 = cx.iter().map(|c| c.0 + c.2).fold(f64::MIN, f64::max);
        let y1 = cx.iter().map(|c| c.1 + c.3).fold(f64::MIN, f64::max);
        (!cx.is_empty() && x1 - x0 > 10.0 && y1 - y0 > 10.0).then_some((x0, y0, x1 - x0, y1 - y0))
    };
    let salvar = move |_| {
        let Some(b) = jpeg(true, None, Vec::new()) else {
            aviso.set("Não consegui montar a foto marcada.".into());
            return;
        };
        spawn_local(async move {
            match chamar::<String>("foto_compartilhar", ArgsImagem { imagem: b }).await {
                Ok(m) | Err(m) => aviso.set(m),
            }
        });
    };
    let ler = move |_| {
        if lendo.get_untracked() {
            return;
        }
        let cx = caixas();
        let recorte = area(&cx);
        let so_dentro = if recorte.is_some() { cx } else { Vec::new() };
        let Some(b) = jpeg(false, recorte, so_dentro) else {
            aviso.set("Não consegui recortar a área marcada.".into());
            return;
        };
        lendo.set(true);
        aviso.set("Lendo a área marcada no próprio celular (sem internet)…".into());
        spawn_local(async move {
            match chamar::<Vec<PalavraT>>("foto_ler_texto", ArgsImagem { imagem: b }).await {
                Ok(p) => {
                    let r = turma.with_value(|t| chamada_da_foto(&p, t, legenda.get_untracked()));
                    if r.colunas > 1 {
                        aviso.set(format!(
                            "A área marcada pegou {} colunas com marcas (outros dias também). Toque em 🧹 Limpar e risque em volta dos NOMES; depois, num OUTRO traço, em volta só da COLUNA DO DIA. O Ordoc lê só o que está dentro dos traços.",
                            r.colunas
                        ));
                    } else if r.faltas.is_empty() && r.presentes.is_empty() {
                        aviso.set(format!(
                            "Li {} palavra(s), mas não reconheci nenhum aluno da turma. Aproxime, risque só os NOMES e a COLUNA DO DIA e tente de novo.",
                            p.len()
                        ));
                    } else {
                        ao_aplicar.run(r);
                        fechar.run(());
                    }
                }
                Err(e) => aviso.set(e),
            }
            lendo.set(false);
        });
    };

    view! {
        <div class="editor-foto" role="dialog" aria-label="Marcar a foto do caderno de chamada">
            <div class="editor-barra">
                <button class="botao" class:sel=move || lapis.get() on:click=move |_| lapis.set(true)>"✏️ Lápis"</button>
                <button class="botao" class:sel=move || !lapis.get() on:click=move |_| lapis.set(false)>"✋ Mover"</button>
                <button class="botao" aria-label="aproximar" on:click=move |_| zoom(1.25)>"🔍+"</button>
                <button class="botao" aria-label="afastar" on:click=move |_| zoom(0.8)>"🔍−"</button>
                <button class="botao" on:click=move |_| ajustar()>"Foto inteira"</button>
                <button class="botao" on:click=move |_| { tracos.update(|t| { t.pop(); }); desenhar(); }>"↶ Desfazer"</button>
                <button class="botao" on:click=move |_| { tracos.set(Vec::new()); desenhar(); }>"🧹 Limpar"</button>
                <button class="botao" on:click=move |_| fechar.run(())>"✕ Fechar"</button>
            </div>
            <p class="editor-explica">"Aproxime a foto e, com o ✏️ lápis, faça um traço em volta dos NOMES e OUTRO traço em volta só da COLUNA DO DIA. O Ordoc lê só o que está dentro dos traços, aqui no celular."</p>
            <canvas class="editor-tela" node_ref=tela
                on:pointerdown=ao_apertar on:pointermove=ao_mover on:pointerup=ao_soltar on:pointercancel=ao_soltar></canvas>
            <div class="editor-legenda">
                <span>"No caderno, a FALTA está marcada com:"</span>
                <button class="chip" class:sel=move || legenda.get().f on:click=move |_| legenda.update(|l| l.f = !l.f)>"F"</button>
                <button class="chip" class:sel=move || legenda.get().x on:click=move |_| legenda.update(|l| l.x = !l.x)>"X"</button>
                <span>"Quem VEIO está:"</span>
                <button class="chip" class:sel=move || legenda.get().branco_e_presenca on:click=move |_| legenda.update(|l| l.branco_e_presenca = true)>"em branco"</button>
                <button class="chip" class:sel=move || !legenda.get().branco_e_presenca on:click=move |_| legenda.update(|l| l.branco_e_presenca = false)>"com P, C ou •"</button>
            </div>
            {move || (!aviso.get().is_empty()).then(|| view! { <p class="editor-aviso">{aviso.get()}</p> })}
            <div class="editor-acoes">
                <button class="botao" on:click=salvar>"💾 Salvar a foto marcada"</button>
                <button class="botao primario" disabled=move || lendo.get() on:click=ler>
                    {move || if lendo.get() { "Lendo…" } else { "🤖 Ler a chamada da área marcada" }}
                </button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn p(t: &str, x: i32, y: i32) -> PalavraT {
        PalavraT { t: t.into(), x, y, w: (t.chars().count() as i32) * 12, h: 20 }
    }

    fn turma() -> Vec<(String, String)> {
        // nomes fictícios, escritos do zero (nunca de aluno real)
        vec![
            ("1".into(), "ANA PAULA EXEMPLO".into()),
            ("2".into(), "BRUNO TESTE SILVA".into()),
            ("3".into(), "CARLA FICTICIA SOUZA".into()),
            ("4".into(), "DANIEL MODELO LIMA".into()),
        ]
    }

    #[test]
    fn foto_com_numero_nome_e_f_na_coluna_do_dia() {
        let palavras = vec![
            p("1", 10, 100), p("ANA", 40, 100), p("PAULA", 90, 101), p("EXEMPLO", 160, 99), p("F", 600, 102),
            p("2", 10, 140), p("BRUNO", 40, 141), p("TESTE", 110, 139), p("SILVA", 180, 140),
            p("3", 10, 180), p("CARLA", 40, 181), p("FICTICIA", 110, 179), p("SOUZA", 220, 180), p("•", 600, 182),
            p("04", 10, 220), p("DANIEL", 40, 221), p("MODELO", 120, 219), p("X", 601, 222),
        ];
        let r = chamada_da_foto(&palavras, &turma(), Legenda::default());
        assert_eq!(r.faltas, vec!["1".to_owned(), "4".to_owned()]);
        assert_eq!(r.presentes, vec!["2".to_owned(), "3".to_owned()]);
        assert_eq!(r.linhas, 4);
    }

    #[test]
    fn inicial_colada_no_nome_nao_vira_falta_e_nome_sem_numero_casa() {
        // "CARLA ... F." com a inicial encostada no nome: não é a coluna do dia
        let palavras = vec![p("CARLA", 40, 100), p("FICTICIA", 110, 100), p("F.", 210, 100), p("BEATRIZ", 40, 140), p("F", 600, 140)];
        let r = chamada_da_foto(&palavras, &turma(), Legenda { branco_e_presenca: true, ..Legenda::default() });
        assert_eq!(r.presentes, vec!["3".to_owned()], "a inicial colada não é falta");
        assert!(r.faltas.is_empty());
        assert_eq!(r.nao_reconhecidas, vec!["BEATRIZ".to_owned()], "quem não é da turma aparece para o professor");
    }

    #[test]
    fn sem_marca_e_presenca_so_quando_o_professor_diz() {
        let palavras = vec![p("2", 10, 100), p("BRUNO", 40, 100), p("TESTE", 110, 100)];
        let so_marcadas = Legenda { branco_e_presenca: false, ..Legenda::default() };
        assert!(chamada_da_foto(&palavras, &turma(), so_marcadas).presentes.is_empty());
        assert_eq!(chamada_da_foto(&palavras, &turma(), Legenda::default()).presentes, vec!["2".to_owned()]);
    }

    #[test]
    fn fa_e_falta_escritos_por_extenso_sao_falta_e_nao_nome() {
        let palavras = vec![
            p("1", 10, 100), p("ANA", 40, 100), p("PAULA", 90, 100), p("FALTA", 600, 100),
            p("2", 10, 140), p("BRUNO", 40, 140), p("TESTE", 110, 140), p("FA", 600, 140),
            p("3", 10, 180), p("CARLA", 40, 180), p("FICTICIA", 110, 180), p("PR", 600, 180),
        ];
        let r = chamada_da_foto(&palavras, &turma(), Legenda::default());
        assert_eq!(r.faltas, vec!["1".to_owned(), "2".to_owned()]);
        assert_eq!(r.presentes, vec!["3".to_owned()]);
    }

    #[test]
    fn numero_com_nome_de_outro_aluno_nao_casa() {
        // número 2 é o BRUNO, mas a linha diz CARLA: não marca ninguém e mostra a linha
        let palavras = vec![p("2", 10, 100), p("CARLA", 40, 100), p("FICTICIA", 110, 100), p("F", 600, 100)];
        let r = chamada_da_foto(&palavras, &turma(), Legenda::default());
        assert!(r.faltas.is_empty() && r.presentes.is_empty());
        assert_eq!(r.nao_reconhecidas, vec!["CARLA FICTICIA".to_owned()]);
    }

    #[test]
    fn aluno_em_duas_linhas_e_linha_com_duas_marcas_ficam_em_duvida() {
        let palavras = vec![
            p("1", 10, 100), p("ANA", 40, 100), p("PAULA", 90, 100), p("F", 600, 100),
            p("1", 10, 140), p("ANA", 40, 140), p("PAULA", 90, 140),
            p("2", 10, 180), p("BRUNO", 40, 180), p("TESTE", 110, 180), p("F", 600, 180), p("C", 630, 180),
        ];
        let r = chamada_da_foto(&palavras, &turma(), Legenda::default());
        assert!(r.faltas.is_empty() && r.presentes.is_empty(), "{r:?}");
        assert_eq!(r.duvidas, vec!["1".to_owned(), "2".to_owned()]);
    }

    #[test]
    fn foto_torta_nao_joga_o_f_na_linha_vizinha() {
        // inclinação de 8%: no x da coluna do dia (600) a linha desce 48 px, mais que a distância entre linhas (40)
        let t = |s: &str, x: i32, y: i32| p(s, x, y + x * 8 / 100);
        let palavras = vec![
            t("1", 10, 100), t("ANA", 40, 100), t("PAULA", 90, 100), t("EXEMPLO", 160, 100), t("F", 600, 100),
            t("2", 10, 140), t("BRUNO", 40, 140), t("TESTE", 110, 140), t("SILVA", 180, 140),
            t("3", 10, 180), t("CARLA", 40, 180), t("FICTICIA", 110, 180), t("SOUZA", 220, 180),
            t("4", 10, 220), t("DANIEL", 40, 220), t("MODELO", 120, 220), t("F", 600, 220),
        ];
        let r = chamada_da_foto(&palavras, &turma(), Legenda::default());
        assert_eq!(r.faltas, vec!["1".to_owned(), "4".to_owned()]);
        assert_eq!(r.presentes, vec!["2".to_owned(), "3".to_owned()]);
    }

    #[test]
    fn area_com_duas_colunas_de_marcas_nao_marca_ninguem() {
        // F de segunda na coluna 600 e F de terça na coluna 700: não dá para saber qual é o dia
        let palavras = vec![
            p("1", 10, 100), p("ANA", 40, 100), p("PAULA", 90, 100), p("F", 600, 100),
            p("2", 10, 140), p("BRUNO", 40, 140), p("TESTE", 110, 140), p("F", 700, 140),
        ];
        let r = chamada_da_foto(&palavras, &turma(), Legenda::default());
        assert_eq!(r.colunas, 2);
        assert!(r.faltas.is_empty() && r.presentes.is_empty());
    }
}
