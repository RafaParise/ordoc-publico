//! Redesign, fase 2 (26/11/2026, `PLANO_UI_ORDOC.md`): os 19 itens do menu viram 5 pilares; cada pilar abre uma
//! tela de cartões no estilo dos Aplicativos da Sala do Futuro, e o cartão leva à tela que já existia (nada some).
//! A IA sai do menu e vira a barra de cima, com chips, a pílula honesta do assistente e o "↻ Atualizar tudo".

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::visao::VisaoEstadoIa;
use serde::Serialize;

use crate::pecas::{CartaoModulo, PilulaEstado, Selo};
use crate::ponte::chamar;
use crate::{tarefas, EstadosPortais, Tela};

#[derive(Serialize)]
struct Nada {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pilar {
    Hoje,
    Aulas,
    Alunos,
    Carreira,
    Portais,
}

impl Pilar {
    pub const TODOS: [Pilar; 5] = [Pilar::Hoje, Pilar::Aulas, Pilar::Alunos, Pilar::Carreira, Pilar::Portais];

    pub fn nome(self) -> &'static str {
        match self {
            Pilar::Hoje => "Hoje",
            Pilar::Aulas => "Aulas e Diário",
            Pilar::Alunos => "Alunos e Docs",
            Pilar::Carreira => "Carreira",
            Pilar::Portais => "Portais e Ajustes",
        }
    }

    pub fn icone(self) -> &'static str {
        match self {
            Pilar::Hoje => "🏠",
            Pilar::Aulas => "📚",
            Pilar::Alunos => "🧑‍🎓",
            Pilar::Carreira => "🎓",
            Pilar::Portais => "🌐",
        }
    }

    /// A tela que o pilar abre.
    pub fn tela(self) -> Tela {
        match self {
            Pilar::Hoje => Tela::Painel,
            Pilar::Aulas => Tela::PilarAulas,
            Pilar::Alunos => Tela::PilarAlunos,
            Pilar::Carreira => Tela::PilarCarreira,
            Pilar::Portais => Tela::PilarPortais,
        }
    }

    /// O pilar de cada tela (para acender o botão certo do menu).
    pub fn de(t: Tela) -> Pilar {
        match t {
            Tela::Painel | Tela::Ia => Pilar::Hoje,
            Tela::PilarAulas | Tela::Sed | Tela::Diario | Tela::Notas | Tela::SalaDoFuturo | Tela::Corrigir | Tela::Ep => Pilar::Aulas,
            Tela::PilarAlunos | Tela::Planos | Tela::PainelAlunos | Tela::RelatorioAluno | Tela::OneDrive | Tela::Canva => Pilar::Alunos,
            Tela::PilarCarreira | Tela::Efape | Tela::Pedidos | Tela::Outlook | Tela::SouSp | Tela::Oportunidades => Pilar::Carreira,
            Tela::PilarPortais | Tela::Portais | Tela::OutrosSistemas | Tela::Revisar | Tela::Ias => Pilar::Portais,
        }
    }
}

/// Um cartão de entrada de uma tela: (tela, ícone, título curto, explicação do "( ? )", dado curto, ação, site).
type Entrada = (Tela, &'static str, &'static str, &'static str, &'static str, &'static str, Option<&'static str>);

fn entradas(p: Pilar) -> &'static [Entrada] {
    match p {
        Pilar::Hoje => &[],
        Pilar::Aulas => &[
            (Tela::Diario, "📝", "Diário de Classe", "Chamada e registro das aulas. O \"Pôr em dia\" mostra o que falta nos 5 dias do prazo de edição.", "chamada e registro, num toque", "Lançar", Some("DiarioProfessor")),
            (Tela::Sed, "📋", "SED", "Professor Presente, Avaliação de Desempenho, Atribuição e Bônus, com os mesmos nomes do menu da SED.", "Professor Presente, Avaliação, Atribuição", "Abrir", Some("Sed")),
            (Tela::Notas, "📊", "Frequência e risco", "Faltas por número da chamada, quem está em risco e o Fechamento do bimestre em 5 etapas. Sem nomes até você tocar.", "faltas, risco e fechamento", "Ver", None),
            (Tela::SalaDoFuturo, "🏫", "Sala do Futuro", "A EP e o Tarefa SP entram por ela. Os aplicativos aparecem com o que falta corrigir.", "EP e Tarefa SP por turma", "Abrir", Some("SalaDoFuturo")),
            (Tela::Corrigir, "✅", "Corrigir", "Envios esperando nota na EP e no Tarefa SP. Um envio por vez; a nota só vai com o seu \"sim\" em cada tarefa.", "envios esperando nota", "Corrigir", Some("EducacaoProfissional")),
        ],
        Pilar::Alunos => &[
            (Tela::Planos, "🗂️", "Planos e aulas", "Recuperação, compensação e aula de última hora, com o texto do escopo-sequência oficial.", "recuperação, compensação, aula", "Abrir", None),
            (Tela::PainelAlunos, "👥", "Painel do aluno", "Um link cifrado por aluno com o que ele fez e o que falta. Publicar pede o seu \"sim\".", "um link por aluno", "Abrir", None),
            (Tela::RelatorioAluno, "📄", "Relatório do aluno", "Tudo o que um estudante fez e o que falta, pronto para copiar ou levar ao conselho.", "pronto para copiar", "Abrir", None),
            (Tela::Canva, "🎨", "Canva Educação", "A IA do Canva recebe o pedido escrito pela IA do Ordoc; apresentações, atividades, cartazes e certificados com o seu login (parceria SEDUC até 2029).", "IA do Canva, slides e cartazes", "Abrir", Some("Canva")),
            (Tela::OneDrive, "☁️", "OneDrive da escola", "A documentação da escola (Avaliação 360) e a pasta do PEI. O Ordoc lê só os nomes dos arquivos.", "documentação e PEI", "Abrir", Some("OneDrive")),
        ],
        Pilar::Carreira => &[
            (Tela::Efape, "🎓", "EFAPE e Multiplica", "As semanas da formação, o vídeo flutuante e os encontros do Multiplica com a pesquisa da SED.", "semanas e encontros", "Abrir", Some("AvaEfape")),
            (Tela::Pedidos, "📨", "Fala.SP", "Protocolos, respostas e réplicas. A IA ajuda a escrever; você confere antes de enviar.", "protocolos e respostas", "Abrir", Some("FalaSp")),
            (Tela::Outlook, "✉️", "Outlook", "E-mails de órgãos oficiais e as reuniões da semana, com entrada no Teams.", "e-mails oficiais e reuniões", "Abrir", Some("Outlook")),
            (Tela::SouSp, "💼", "SOU SP", "Holerite, férias e vida funcional.", "holerite e vida funcional", "Abrir", Some("SouSp")),
            (Tela::Oportunidades, "🏆", "Oportunidades", "Concursos, seleções, aplicação de provas e atribuição, com os prazos na agenda.", "concursos e prazos", "Abrir", None),
        ],
        Pilar::Portais => &[
            (Tela::Portais, "🌐", "Portais oficiais", "O site oficial de cada sistema, aberto dentro do Ordoc, sem instalar o app de cada um. O Ordoc nunca guarda senha.", "sites oficiais aqui dentro", "Abrir", None),
            (Tela::Ias, "🤖", "IAs", "IA do Ordoc (a barra de cima, com atalhos de cada tela), Univo (as suas IAs do celular e do PC) e IA do Canva.", "Ordoc, Univo e Canva", "Abrir", None),
            (Tela::OutrosSistemas, "🧭", "Outros sistemas", "Diário Oficial, Atendimento, Portalnet (GDAE), Escola Total (Super BI) e Intranet.", "Diário Oficial, GDAE, Super BI", "Abrir", None),
            (Tela::Revisar, "🛠️", "Modo técnico", "O diagnóstico do app: o que fez, o que falhou e as medidas do modo desenvolvedor.", "diagnóstico e medidas", "Abrir", None),
        ],
    }
}

/// Tela de um pilar: os cartões das telas dele. O selo mostra o login do site original (aprendido pelo uso).
#[component]
pub fn TelaPilar(pilar: Pilar) -> impl IntoView {
    let estados = expect_context::<EstadosPortais>();
    let cartoes = entradas(pilar)
        .iter()
        .map(|&(tela, icone, titulo, ajuda, dado, acao, site)| {
            let selo = Signal::derive(move || {
                site.map(|id| match estados.de(id).map(|(c, _)| c).as_deref() {
                    Some("verde") => Selo::novo("conectado", "verde"),
                    Some("vermelho") => Selo::novo("entrar", "vermelho"),
                    _ => Selo::novo("conferir", "neutro"),
                })
            });
            match site {
                Some(s) => view! {
                    <CartaoModulo icone=icone titulo=titulo ajuda=ajuda dado=dado.to_owned() selo=selo ir=tela acao=acao site=s/>
                }
                .into_any(),
                None => view! {
                    <CartaoModulo icone=icone titulo=titulo ajuda=ajuda dado=dado.to_owned() selo=selo ir=tela acao=acao/>
                }
                .into_any(),
            }
        })
        .collect::<Vec<_>>();
    view! {
        // central de documentos (v2, fase 5): no alto de Alunos e Docs, em 3 toques
        {(pilar == Pilar::Alunos).then(|| view! {
            <h2>"Central de documentos"</h2>
            <crate::documentos::CentralDocumentos/>
        })}
        <div class="grade-modulos">{cartoes}</div>
        // Ajustes (v2, fase 7): a mesma Aparência do botão Aa, num lugar fixo para quem procura em Ajustes
        {(pilar == Pilar::Portais).then(|| view! {
            <h2>"Acessibilidade e aparência"</h2>
            <Aparencia/>
            <CartaoUnivo/>
            // pareamento (v2, fase 7): saiu do fim de Hoje e mora em Ajustes
            <details class="topico">
                <summary><span class="topico-nome">"PC e celular (pareamento)"</span></summary>
                <crate::pareamento::CartaoPareamento/>
            </details>
        })}
    }
}

/// Quantos sistemas do pilar faltam entrar, com a mesma regra e a mesma lista do "Falta entrar em N" da tela Hoje
/// (`SISTEMAS_COM_LOGIN`; tudo o que não está verde): a soma dos pilares bate com o número de Hoje.
pub fn pendencias(p: Pilar, cor_de: impl Fn(&str) -> Option<String>) -> usize {
    entradas(p)
        .iter()
        .filter_map(|e| e.6)
        .filter(|id| crate::SISTEMAS_COM_LOGIN.iter().any(|(l, _)| l == id))
        .filter(|id| cor_de(id).as_deref() != Some("verde"))
        .count()
}

/// Menu em 5 pilares (lateral deitado/PC; barra embaixo no celular em pé). O número no pilar = sistemas pedindo para
/// entrar de novo (cor + número + texto no aria-label).
#[component]
pub fn MenuPilares(tela: ReadSignal<Tela>, set_tela: WriteSignal<Tela>) -> impl IntoView {
    let estados = expect_context::<EstadosPortais>();
    let botoes = Pilar::TODOS
        .iter()
        .map(|&p| {
            let n = Signal::derive(move || pendencias(p, |id| estados.de(id).map(|(c, _)| c)));
            let rotulo = move || match n.get() {
                0 => p.nome().to_owned(),
                1 => format!("{}: falta entrar em 1 sistema", p.nome()),
                k => format!("{}: falta entrar em {k} sistemas", p.nome()),
            };
            view! {
                <button class="pilar" class:ativo=move || Pilar::de(tela.get()) == p title=rotulo aria-label=rotulo
                    on:click=move |_| set_tela.set(p.tela())>
                    <span class="pilar-icone" aria-hidden="true">{p.icone()}</span>
                    <span class="pilar-nome">{p.nome()}</span>
                    <Show when=move || { n.get() > 0 }>
                        <span class="pilar-num" aria-hidden="true">{move || n.get()}</span>
                    </Show>
                </button>
            }
        })
        .collect::<Vec<_>>();
    view! { <div class="pilares">{botoes}</div> }
}

/// Abas do pilar (v2, fase 4): "Visão geral" (a tela de cartões) e uma aba por tela do pilar, embaixo da faixa azul.
/// Troca de tela dentro do mesmo assunto sem voltar aos cartões. Hoje não tem abas.
#[component]
pub fn Abas(tela: ReadSignal<Tela>, set_tela: WriteSignal<Tela>) -> impl IntoView {
    move || {
        let p = Pilar::de(tela.get());
        if p == Pilar::Hoje {
            return None;
        }
        let atual = tela.get();
        let mut abas = vec![("Visão geral", p.tela())];
        abas.extend(entradas(p).iter().map(|e| (e.2, e.0)));
        let botoes = abas
            .into_iter()
            .map(|(nome, t)| {
                let ativa = t == atual;
                view! {
                    <button class="aba" class:ativa=ativa aria-current=ativa.then_some("page")
                        on:click=move |_| set_tela.set(t)>{nome}</button>
                }
            })
            .collect::<Vec<_>>();
        Some(view! { <nav class="abas" aria-label=format!("Telas de {}", p.nome())>{botoes}</nav> })
    }
}

/// A situação da ligação com o Univo em linguagem simples (sem "pipe") e se dá para parear daqui.
pub fn univo_em_palavras(situacao: &str) -> (String, bool) {
    if situacao.starts_with("ligada") {
        ("Ligado: depois de parear, o Univo do PC pode mandar pedidos.".to_owned(), true)
    } else if situacao.contains("ordoc://") {
        ("Ligado: o Univo do celular pode abrir o Ordoc com um pedido, que aparece aqui para você revisar. Como outro app também pode mandar um link, ele aparece como origem não verificada.".to_owned(), false)
    } else if situacao.contains("só no Windows") {
        ("Neste celular a ligação com o Univo ainda não existe; ela funciona no Ordoc do PC.".to_owned(), false)
    } else if situacao.contains("já está em uso") {
        ("Desligado: já há outro Ordoc aberto neste PC.".to_owned(), false)
    } else if situacao.contains("cofre") {
        ("Desligado: o Windows não entregou a chave de segurança. Feche e abra o Ordoc.".to_owned(), false)
    } else if situacao.starts_with("ligando") {
        ("Ligando…".to_owned(), false)
    } else {
        (situacao.to_owned(), false)
    }
}

/// Univo em Ajustes (v2, fase 7; "sim" do Rafael em 26/11/2026): a ligação com o assistente dele, em linguagem simples.
/// O Univo só PEDE (abrir uma tela, preparar um texto); quem faz é o Ordoc, e nada roda sem o toque do professor.
/// Os pedidos e o pareamento são os mesmos da tela da IA (`estado_ponte`, `parear_ponte`).
#[component]
pub fn CartaoUnivo() -> impl IntoView {
    use ordoc_core::visao::VisaoPonte;
    let (ponte, set_ponte) = signal::<Option<Result<VisaoPonte, String>>>(None);
    spawn_local(async move { set_ponte.set(Some(chamar::<VisaoPonte>("estado_ponte", Nada {}).await)) });
    let (codigo, set_codigo) = signal(String::new());
    let parear = move |_| {
        spawn_local(async move {
            match chamar::<String>("parear_ponte", Nada {}).await {
                Ok(c) => set_codigo.set(format!("Digite no Univo: {c} (vale 2 minutos, 3 tentativas)")),
                Err(e) => set_codigo.set(e),
            }
        });
    };
    let ir = use_context::<WriteSignal<Tela>>();
    let pode_parear = move || ponte.get().and_then(Result::ok).is_some_and(|p| univo_em_palavras(&p.situacao).1);
    let situacao = move || match ponte.get() {
        None => "Verificando a ligação…".to_owned(),
        Some(Err(e)) => e,
        Some(Ok(p)) => {
            let (frase, _) = univo_em_palavras(&p.situacao);
            match p.pedidos.len() {
                0 => frase,
                1 => format!("{frase} 1 pedido esperando você."),
                n => format!("{frase} {n} pedidos esperando você."),
            }
        }
    };
    view! {
        <h2>"Univo"</h2>
        <section class="cartao-univo">
            <p>"O Univo, o seu assistente do PC e do celular, pode pedir ao Ordoc para abrir uma tela ou preparar um texto. "
                "Ele não lê o banco, as senhas nem os dados de aluno; quem faz é o Ordoc, e cada escrita em portal pede o seu \"sim\"."</p>
            <p class="meta">{situacao}</p>
            <div class="chips">
                <Show when=pode_parear>
                    <button class="botao" on:click=parear>"Parear com o Univo"</button>
                </Show>
                <button class="botao" on:click=move |_| { if let Some(ir) = ir { ir.set(Tela::Ia); } }>"Ver os pedidos"</button>
            </div>
            <p class="mono">{move || codigo.get()}</p>
        </section>
    }
}

/// Texto da bolinha de login (SED, Sala do Futuro).
pub fn texto_logins(l: (bool, bool)) -> &'static str {
    match l {
        (true, true) => "Dentro da SED e da Sala do Futuro",
        (true, false) => "Dentro da SED; falta entrar na Sala do Futuro (toque aqui)",
        (false, true) => "Dentro da Sala do Futuro; falta entrar na SED (toque aqui)",
        (false, false) => "Fora da SED e da Sala do Futuro: toque aqui para entrar",
    }
}

/// O pedido escrito na barra de cima, para a tela da IA responder ao abrir.
#[derive(Clone, Copy)]
pub struct PedidoIa(pub RwSignal<String>);

/// Ação da tela pedida pela barra de cima (fase 2, 27/11/2026): a tela aberta escuta e roda o MESMO botão que já
/// tem (ex.: "diario.por_em_dia"), com a mesma caixa do Sim. Ids em `ordoc_core::atalhos::ACOES`.
#[derive(Clone, Copy)]
pub struct AcaoPedida(pub RwSignal<Option<&'static str>>);

/// Barra de cima: "Peça algo ao Ordoc…" com os atalhos DA TELA ABERTA (`ordoc_core::atalhos`), a pílula do
/// assistente (verde só com motor de pé) e ↻. Opcional (pedido de 27/11/2026): "Esconder" recolhe o pedido e os
/// atalhos e deixa só "🤖 Pedir ao Ordoc"; a escolha fica guardada no aparelho.
#[component]
pub fn BarraCima(tela: ReadSignal<Tela>, set_tela: WriteSignal<Tela>) -> impl IntoView {
    let pedido = expect_context::<PedidoIa>();
    let acao_pedida = expect_context::<AcaoPedida>();
    let aberta = RwSignal::new(crate::ponte::preferencia("ordoc.barra_ia").as_deref() != Some("escondida"));
    let alternar = move |_| {
        let nova = !aberta.get_untracked();
        aberta.set(nova);
        crate::ponte::guardar_preferencia("ordoc.barra_ia", if nova { "aberta" } else { "escondida" });
    };
    let aparencia = RwSignal::new(false);
    let (texto, set_texto) = signal(String::new());
    let (estado, set_estado) = signal::<Option<VisaoEstadoIa>>(None);
    spawn_local(async move { set_estado.set(chamar::<VisaoEstadoIa>("estado_ia", Nada {}).await.ok()) });
    let _ = estado;
    // 28/11/2026 (pedido do Rafael): a bolinha da barra de cima diz se você está DENTRO da SED e da Sala do Futuro:
    // vermelha = em nenhuma, amarela = só numa, verde = nas duas. Tocar leva a Hoje ("Entrar em todos os sistemas").
    let estados = expect_context::<EstadosPortais>();
    let dentro = move |id: &str| estados.de(id).is_some_and(|(c, _)| c == "verde");
    let logins = move || (dentro("Sed"), dentro("SalaDoFuturo"));
    let pilula_icone = Signal::derive(move || {
        match logins() {
            (true, true) => "🟢",
            (false, false) => "🔴",
            _ => "🟡",
        }
        .to_owned()
    });
    let pilula_texto = Signal::derive(move || texto_logins(logins()).to_owned());
    let pilula_cor = Signal::derive(move || {
        match logins() {
            (true, true) => "verde",
            (false, false) => "vermelho",
            _ => "amarelo",
        }
        .to_owned()
    });
    let pedir = move |t: String| {
        if t.trim().is_empty() {
            set_tela.set(Tela::Ia);
            return;
        }
        pedido.0.set(t.trim().to_owned());
        set_texto.set(String::new());
        set_tela.set(Tela::Ia);
    };
    // 🎙️ (v2): a fala vira o pedido e a tela da IA diz o que entendeu antes de qualquer coisa (nunca age só pelo áudio)
    let ouvindo = RwSignal::new(false);
    let (aviso_voz, set_aviso_voz) = signal(String::new());
    let falar = move |_| {
        ouvindo.set(true);
        set_aviso_voz.set(String::new());
        spawn_local(async move {
            match chamar::<String>("ouvir_voz", Nada {}).await {
                Ok(t) if t.trim().is_empty() => set_aviso_voz.set("Não ouvi nada. Toque em 🎙️ e fale de novo.".to_owned()),
                Ok(t) => pedir(t),
                Err(e) => set_aviso_voz.set(e),
            }
            ouvindo.set(false);
        });
    };
    let fundo = expect_context::<tarefas::Tarefas>();
    let lendo = fundo.rodando(&["atualizar_tudo"]);
    let atualizar = move |_| {
        fundo.rodar::<String>("Atualizar tudo", "Começando (um portal por vez)", Tela::Painel, "atualizar_tudo", String::clone, |_| {});
    };
    // atalhos da tela aberta (a tela da IA mostra os de Hoje)
    // só nas telas com atalhos próprios (Diário, SED, Frequência...): em Hoje, nos pilares e na IA a linha não existe
    // (medida no A12, 27/11: a linha a mais custava 1 rolagem no PDF comum e no Plano de recuperação)
    let chips = move || {
        let id = tela.get().id();
        if id != "painel" && ordoc_core::atalhos::TELAS.contains(&id) { ordoc_core::atalhos::da_tela(id) } else { &[][..] }
    };
    let sobre = move || {
        let t = tela.get();
        if t == Tela::Painel || t == Tela::Ia { String::new() } else { format!("Sobre: {}", crate::nome_da_tela(t)) }
    };
    view! {
        <div class="barra-cima" class:recolhida=move || !aberta.get()>
            <Show when=move || aberta.get() fallback=move || view! {
                <button class="botao primario mostrar-ia" aria-expanded="false" on:click=alternar>
                    <span aria-hidden="true">"🤖"</span>" Pedir ao Ordoc"</button>
            }>
                <form class="pedir" on:submit=move |ev| { ev.prevent_default(); pedir(texto.get_untracked()); }>
                    <input type="text" placeholder="Peça algo ao Ordoc…" aria-label="Peça algo ao Ordoc"
                        prop:value=move || texto.get() on:input=move |ev| set_texto.set(event_target_value(&ev))/>
                    <button type="button" class="botao falar" aria-label="Falar o pedido" title="Falar o pedido"
                        disabled=move || ouvindo.get() on:click=falar>{move || if ouvindo.get() { "🎙️…" } else { "🎙️" }}</button>
                    <button type="submit" class="botao primario">"Pedir"</button>
                    <button type="button" class="botao esconder-ia" aria-expanded="true" title="Esconder a barra da IA"
                        on:click=alternar>"▴ Esconder"</button>
                </form>
                <p class="erro" role="status">{move || aviso_voz.get()}</p>
                {move || (!chips().is_empty()).then(|| view! {
                    <div class="chips" role="group" aria-label="Atalhos da IA para esta tela">
                        <span class="meta sobre-tela">{sobre()}</span>
                        {chips().iter().map(|at| {
                            let frase = at.frase;
                            match at.acao {
                                // ação da própria tela: roda aqui mesmo, sem ir à conversa
                                Some(acao) => view! {
                                    <button class="chip acao-tela" on:click=move |_| acao_pedida.0.set(Some(acao))>{at.rotulo}</button>
                                }.into_any(),
                                None => view! { <button class="chip" on:click=move |_| pedir(frase.to_owned())>{at.rotulo}</button> }.into_any(),
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                })}
            </Show>
            <button class="botao-pilula" aria-label=move || pilula_texto.get() title=move || pilula_texto.get()
                on:click=move |_| set_tela.set(Tela::Painel)>
                <PilulaEstado icone=pilula_icone texto=pilula_texto cor=pilula_cor/>
            </button>
            <button class="botao aa" aria-label="Tema e tamanho do texto" title="Tema e tamanho do texto"
                aria-expanded=move || aparencia.get().to_string() on:click=move |_| aparencia.update(|a| *a = !*a)>"Aa"</button>
            <button class="botao atualizar" title="Atualizar tudo (um sistema por vez)" aria-label="Atualizar tudo"
                disabled=move || lendo.get() on:click=atualizar>
                {move || if lendo.get() { "↻ Atualizando…" } else { "↻" }}
            </button>
        </div>
        <Show when=move || aparencia.get()>
            <Aparencia/>
        </Show>
    }
}

/// Tema e tamanho do texto (acessibilidade, v2 de 26/11/2026): fica no fluxo, embaixo da barra, sem cobrir nada.
#[component]
pub fn Aparencia() -> impl IntoView {
    let (tema, set_tema) = signal(crate::ponte::tema_salvo());
    let (fonte, set_fonte) = signal(crate::ponte::fonte_salva());
    let temas = [("auto", "Automático"), ("escuro", "Escuro"), ("claro", "Claro"), ("alto-contraste", "Alto contraste")];
    let fontes = [(100u32, "Padrão"), (115, "Grande"), (130, "Extra grande")];
    view! {
        <section class="aparencia" aria-label="Aparência">
            <div class="grupo">
                <span class="rotulo">"Tema"</span>
                {temas.iter().map(|&(id, nome)| view! {
                    <button class="chip" aria-pressed=move || (tema.get() == id).to_string() class:ativo=move || tema.get() == id
                        on:click=move |_| { crate::ponte::aplicar_tema(id); set_tema.set(id.to_owned()); }>{nome}</button>
                }).collect::<Vec<_>>()}
            </div>
            <div class="grupo">
                <span class="rotulo">"Texto"</span>
                {fontes.iter().map(|&(pct, nome)| view! {
                    <button class="chip" aria-pressed=move || (fonte.get() == pct).to_string() class:ativo=move || fonte.get() == pct
                        on:click=move |_| { crate::ponte::aplicar_fonte(pct); set_fonte.set(pct); }>{format!("{nome} {pct}%")}</button>
                }).collect::<Vec<_>>()}
            </div>
        </section>
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_tela_tem_pilar_e_cada_entrada_volta_ao_seu_pilar() {
        for p in Pilar::TODOS {
            assert_eq!(Pilar::de(p.tela()), p, "{p:?}");
            for e in entradas(p) {
                assert_eq!(Pilar::de(e.0), p, "{:?} fora do pilar {p:?}", e.0);
            }
        }
        // nenhuma tela do menu antigo ficou sem cartão (Painel e Ia ficam em Hoje / barra de cima; Ep é alias)
        let todas: Vec<Tela> = Pilar::TODOS.iter().flat_map(|p| entradas(*p).iter().map(|e| e.0)).collect();
        for t in [
            Tela::Diario, Tela::Sed, Tela::Notas, Tela::SalaDoFuturo, Tela::Corrigir, Tela::Planos, Tela::PainelAlunos,
            Tela::RelatorioAluno, Tela::OneDrive, Tela::Efape, Tela::Pedidos, Tela::Outlook, Tela::SouSp,
            Tela::Oportunidades, Tela::Portais, Tela::OutrosSistemas, Tela::Revisar,
        ] {
            assert!(todas.contains(&t), "{t:?} sem cartão");
        }
    }

    #[test]
    fn univo_em_linguagem_simples_e_parear_so_onde_existe() {
        assert!(univo_em_palavras("ligada (pipe local, só com pareamento)").1);
        let (f, p) = univo_em_palavras("só no Windows por enquanto");
        assert!(!p && f.contains("celular") && !f.contains("pipe"));
        assert!(!univo_em_palavras("desligada: o nome do pipe já está em uso (outro Ordoc aberto?)").0.contains("pipe"));
        let (f, p) = univo_em_palavras("pelo link ordoc:// (o Univo do celular abre o Ordoc com um pedido)");
        assert!(!p && f.starts_with("Ligado") && !f.contains("ordoc://"));
    }

    #[test]
    fn numero_dos_pilares_soma_o_falta_entrar_da_tela_hoje() {
        let cor = |id: &str| match id {
            "Sed" | "SalaDoFuturo" => Some("verde".to_owned()),
            "Outlook" => Some("vermelho".to_owned()),
            _ => None,
        };
        assert_eq!(pendencias(Pilar::Aulas, cor), 2, "EP e Diário sem login visto");
        assert_eq!(pendencias(Pilar::Carreira, cor), 3, "EFAPE, SOU SP e Outlook; Fala.SP fica fora do Entrar em todos");
        assert_eq!(pendencias(Pilar::Hoje, cor), 0);
        // nenhum verde: a soma dos pilares é a lista inteira do "Entrar em todos"
        let soma: usize = Pilar::TODOS.iter().map(|p| pendencias(*p, |_| None)).sum();
        assert_eq!(soma, crate::SISTEMAS_COM_LOGIN.len());
    }
}

/// As IAs num lugar só (pedido de 27/11/2026): o que cada uma faz e o botão de abrir. Nenhuma recebe dado de aluno:
/// a do Ordoc trabalha no aparelho (e só manda ao online o texto higienizado), o Univo não lê o banco nem os portais, e
/// o pedido à IA do Canva passa pelo higienizador.
#[component]
pub fn TelaIas() -> impl IntoView {
    let ir = use_context::<WriteSignal<Tela>>();
    let abrir = move |t: Tela| {
        if let Some(ir) = ir {
            ir.set(t);
        }
    };
    view! {
        <div class="grade-modulos">
            <article class="cartao-modulo">
                <h2><span aria-hidden="true">"🧠"</span>" IA do Ordoc"</h2>
                <p>"Peça em português ou pela voz (🎙️). A barra de cima mostra atalhos da tela aberta: no Diário, ver o que falta, replicar as chamadas e lançar os registros; na Frequência, quem está em risco. Ela diz o que entendeu antes de agir, e nada é gravado num portal sem o seu \"sim\". A barra pode ser escondida (▴ Esconder)."</p>
                <button class="botao primario" on:click=move |_| abrir(Tela::Ia)>"Abrir a IA do Ordoc"</button>
            </article>
            <article class="cartao-modulo">
                <h2><span aria-hidden="true">"🔗"</span>" Univo"</h2>
                <p>"As suas IAs do celular (Qwen no Termux) e do PC (Hermes). Elas mandam pedidos ao Ordoc pela ponte, e o Ordoc é quem executa nos portais."</p>
                <CartaoUnivo/>
            </article>
            <article class="cartao-modulo">
                <h2><span aria-hidden="true">"🎨"</span>" IA do Canva"</h2>
                <p>"O Ordoc escreve o roteiro (estilo, textos exatos e o espaço das figuras) e leva à IA do Canva com o seu login. Em \"Minha conta do Canva\" você vê os seus designs, baixa em PDF e manda as figuras exatas para os Uploads."</p>
                <button class="botao primario" on:click=move |_| abrir(Tela::Canva)>"Abrir o Canva Educação"</button>
            </article>
        </div>
    }
}
