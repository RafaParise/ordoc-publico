//! Pares confiáveis e números de sequência do canal P2P PC <-> Android (`ordoc-sync::p2p`).
//!
//! - Um par só é gravado depois de o professor conferir o código de 6 dígitos nos dois aparelhos (o `ordoc-sync`
//!   chama `gravar_par` só nesse momento). A chave pública do manifesto público da bancada NUNCA entra aqui.
//! - `p2p_seq` guarda o último número de quadro enviado e o último aceito de cada par. `aceitar_seq_recebido` sobe
//!   o número numa única instrução (`UPDATE ... WHERE ultimo_seq < ?`), então dois quadros iguais ao mesmo tempo
//!   não passam os dois: só um é aceito (anti-replay).
//! - Despareamento (`remover_par`) apaga o par e os números dele numa transação.
//! - Cada pareamento tem uma `epoca` (16 bytes sorteados pelos dois aparelhos, migração v3). Os números de
//!   sequência só andam para um par que existe COM aquela época: canal aberto de um par removido ou pareado de
//!   novo para de funcionar (`StorageError::ParNaoPareado`) e nunca recria linha órfã.

use ordoc_core::OperacaoRemota;
use rusqlite::{params, OptionalExtension};

use crate::error::{Result, StorageError};
use crate::BancoOrdoc;

/// Um aparelho pareado.
#[derive(Clone, PartialEq, Eq)]
pub struct ParConfiavel {
    /// 32 letras hexadecimais derivadas da chave pública (ver `ordoc-sync::p2p::identidade::id_do_aparelho`).
    pub device_id: String,
    pub chave_publica: [u8; 32],
    /// Nome que o professor reconhece ("PC da escola", "A12"), até 40 caracteres.
    pub nome: String,
    pub pareado_em: i64,
    /// 32 letras hexadecimais minúsculas, iguais nos dois aparelhos; mudam a cada pareamento.
    pub epoca: String,
}

// A chave pública não é segredo, mas o Debug mostra só o começo (log curto e sem nada a mais).
impl std::fmt::Debug for ParConfiavel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParConfiavel")
            .field("device_id", &self.device_id)
            .field("nome", &self.nome)
            .field("pareado_em", &self.pareado_em)
            .field("epoca", &self.epoca)
            .finish_non_exhaustive()
    }
}

/// Qual dos dois números de sequência.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirecaoSeq {
    Enviado,
    Recebido,
}

impl DirecaoSeq {
    fn como_texto(self) -> &'static str {
        match self {
            DirecaoSeq::Enviado => "enviado",
            DirecaoSeq::Recebido => "recebido",
        }
    }
}

fn invalido(motivo: &'static str) -> StorageError {
    StorageError::ParInvalido(motivo)
}

type LinhaPar = (String, Vec<u8>, String, i64, String);

fn par_da_linha(row: &rusqlite::Row<'_>) -> rusqlite::Result<LinhaPar> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
}

fn hex_minusculo(texto: &str, letras: usize) -> bool {
    texto.len() == letras && texto.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

const COLUNAS: &str = "device_id, chave_publica, nome, pareado_em, epoca";

fn montar_par((device_id, chave, nome, pareado_em, epoca): LinhaPar) -> Result<ParConfiavel> {
    let chave_publica: [u8; 32] = chave
        .as_slice()
        .try_into()
        .map_err(|_| invalido("chave pública sem 32 bytes no banco"))?;
    Ok(ParConfiavel {
        device_id,
        chave_publica,
        nome,
        pareado_em,
        epoca,
    })
}

/// O que aconteceu com uma operação recebida do par (repasse da Outbox).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repasse {
    /// Entrou (ou atualizou) na fila deste aparelho.
    Aplicada,
    /// Já estava aqui (mesma versão ou mesmo conteúdo): nada mudou.
    JaTinha,
    /// O professor mudou este item AQUI depois do último repasse: a versão daqui fica.
    Conflito,
}

impl BancoOrdoc {
    /// Grava (ou atualiza) um par. Pareamento novo (época diferente) ou chave diferente recomeçam os números de
    /// sequência dele: os quadros do pareamento antigo já não abrem (a época está no AAD).
    pub fn gravar_par(&self, par: &ParConfiavel) -> Result<()> {
        let id = par.device_id.as_str();
        if !hex_minusculo(id, 32) {
            return Err(invalido("device_id precisa de 32 letras hexadecimais minúsculas"));
        }
        if !hex_minusculo(&par.epoca, 32) {
            return Err(invalido("época do pareamento precisa de 32 letras hexadecimais minúsculas"));
        }
        let nome = par.nome.trim();
        if nome.is_empty() || nome.chars().count() > 40 || nome.chars().any(char::is_control) {
            return Err(invalido("nome do aparelho vazio, longo ou com caractere de controle"));
        }
        let tx = self.conn.unchecked_transaction()?;
        let anterior: Option<(Vec<u8>, String)> = tx
            .query_row(
                "SELECT chave_publica, epoca FROM pares_confiaveis WHERE device_id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if anterior.is_some_and(|(c, e)| c != par.chave_publica.as_slice() || e != par.epoca) {
            tx.execute("DELETE FROM p2p_seq WHERE device_id = ?1", [id])?;
        }
        tx.execute(
            "INSERT INTO pares_confiaveis (device_id, chave_publica, nome, pareado_em, epoca)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (device_id) DO UPDATE SET chave_publica = excluded.chave_publica,
                 nome = excluded.nome, pareado_em = excluded.pareado_em, epoca = excluded.epoca",
            params![id, par.chave_publica.as_slice(), nome, par.pareado_em, par.epoca],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn obter_par(&self, device_id: &str) -> Result<Option<ParConfiavel>> {
        self.conn
            .query_row(
                &format!("SELECT {COLUNAS} FROM pares_confiaveis WHERE device_id = ?1"),
                [device_id],
                par_da_linha,
            )
            .optional()?
            .map(montar_par)
            .transpose()
    }

    pub fn listar_pares(&self) -> Result<Vec<ParConfiavel>> {
        let mut st =
            self.conn.prepare(&format!("SELECT {COLUNAS} FROM pares_confiaveis ORDER BY pareado_em, device_id"))?;
        let linhas = st.query_map([], par_da_linha)?.collect::<rusqlite::Result<Vec<_>>>()?;
        linhas.into_iter().map(montar_par).collect()
    }

    /// Despareia: apaga o par, os números de sequência e o registro de repasse dele. `true` se existia.
    pub fn remover_par(&self, device_id: &str) -> Result<bool> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM p2p_seq WHERE device_id = ?1", [device_id])?;
        tx.execute("DELETE FROM p2p_repasse WHERE device_id = ?1", [device_id])?;
        let n = tx.execute("DELETE FROM pares_confiaveis WHERE device_id = ?1", [device_id])?;
        tx.commit()?;
        Ok(n > 0)
    }

    /// O próximo número de quadro para enviar a este par (1, 2, 3...), na época `epoca` do pareamento. Gravado
    /// ANTES do envio: se o quadro se perder, o número não é reusado (o outro lado aceita qualquer número maior
    /// que o último). Par removido ou pareado de novo: `ParNaoPareado`.
    pub fn proximo_seq_enviado(&self, device_id: &str, epoca: &str) -> Result<u64> {
        let tx = self.conn.unchecked_transaction()?;
        let n = tx.execute(
            "INSERT INTO p2p_seq (device_id, direcao, ultimo_seq)
             SELECT ?1, 'enviado', 1 WHERE EXISTS
                 (SELECT 1 FROM pares_confiaveis WHERE device_id = ?1 AND epoca = ?2)
             ON CONFLICT (device_id, direcao) DO UPDATE SET ultimo_seq = ultimo_seq + 1",
            [device_id, epoca],
        )?;
        if n == 0 {
            return Err(StorageError::ParNaoPareado);
        }
        let seq: i64 = tx.query_row(
            "SELECT ultimo_seq FROM p2p_seq WHERE device_id = ?1 AND direcao = 'enviado'",
            [device_id],
            |r| r.get(0),
        )?;
        tx.commit()?;
        u64::try_from(seq).map_err(|_| invalido("número de sequência negativo no banco"))
    }

    /// Aceita o quadro de número `seq` deste par (na época `epoca`) só se for MAIOR que o último aceito (e grava).
    /// `false` = repetido ou atrasado (replay): o quadro deve ser descartado. Par removido ou pareado de novo:
    /// `ParNaoPareado`. Chame só DEPOIS de autenticar o quadro, para um estranho não "gastar" números do par.
    pub fn aceitar_seq_recebido(&self, device_id: &str, epoca: &str, seq: u64) -> Result<bool> {
        let seq = i64::try_from(seq).map_err(|_| invalido("número de sequência grande demais"))?;
        let tx = self.conn.unchecked_transaction()?;
        let pareado: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM pares_confiaveis WHERE device_id = ?1 AND epoca = ?2)",
            [device_id, epoca],
            |r| r.get(0),
        )?;
        if !pareado {
            return Err(StorageError::ParNaoPareado);
        }
        if seq < 1 {
            return Ok(false);
        }
        let n = tx.execute(
            "INSERT INTO p2p_seq (device_id, direcao, ultimo_seq) VALUES (?1, 'recebido', ?2)
             ON CONFLICT (device_id, direcao) DO UPDATE SET ultimo_seq = excluded.ultimo_seq
             WHERE p2p_seq.ultimo_seq < excluded.ultimo_seq",
            params![device_id, seq],
        )?;
        tx.commit()?;
        Ok(n == 1)
    }

    /// O último número gravado (0 se nenhum).
    pub fn ultimo_seq(&self, device_id: &str, direcao: DirecaoSeq) -> Result<u64> {
        let v: Option<i64> = self
            .conn
            .query_row(
                "SELECT ultimo_seq FROM p2p_seq WHERE device_id = ?1 AND direcao = ?2",
                params![device_id, direcao.como_texto()],
                |r| r.get(0),
            )
            .optional()?;
        u64::try_from(v.unwrap_or(0)).map_err(|_| invalido("número de sequência negativo no banco"))
    }

    /// Recebe uma operação que o par passou pelo canal (repasse da Outbox) e a põe na fila DESTE aparelho, numa
    /// transação. A versão do outro lado é `(criado_remoto, versao_remota)`, comparada nessa ordem:
    /// - igual ou mais velha que a última recebida da mesma chave: `JaTinha` (reenvio depois de confirmação perdida);
    /// - o item daqui já tem o MESMO conteúdo: `JaTinha` (nada volta à fila: o que já foi ao portal não sai de novo);
    /// - o item daqui foi mudado AQUI depois do último repasse (ou nasceu aqui): `Conflito`, a versão daqui fica;
    /// - senão enfileira (o `ON CONFLICT` da Outbox atualiza o item e sobe a versão local): `Aplicada`.
    ///
    /// Par que não existe mais: `ParNaoPareado`.
    pub fn receber_repasse(
        &self,
        device_id: &str,
        criado_remoto: i64,
        versao_remota: i64,
        operacao: &OperacaoRemota,
    ) -> Result<Repasse> {
        if versao_remota < 1 {
            return Err(invalido("versão do repasse menor que 1"));
        }
        let agora = self.agora();
        let tx = self.conn.unchecked_transaction()?;
        let existe: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM pares_confiaveis WHERE device_id = ?1)",
            [device_id],
            |r| r.get(0),
        )?;
        if !existe {
            return Err(StorageError::ParNaoPareado);
        }
        let ja: Option<(i64, i64, i64)> = tx
            .query_row(
                "SELECT criado_remoto, versao_remota, versao_local FROM p2p_repasse
                 WHERE device_id = ?1 AND chave_idempotencia = ?2",
                params![device_id, operacao.chave_idempotencia],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if ja.is_some_and(|(c, v, _)| (c, v) >= (criado_remoto, versao_remota)) {
            return Ok(Repasse::JaTinha); // a transação cai sem gravar nada
        }
        let local: Option<(String, i64)> = tx
            .query_row(
                "SELECT payload, versao FROM outbox WHERE chave_idempotencia = ?1",
                [&operacao.chave_idempotencia],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let mesmo_conteudo = |payload: &str| {
            serde_json::from_str::<serde_json::Value>(payload).ok().as_ref() == Some(&operacao.payload)
        };
        let resultado = match &local {
            Some((payload, _)) if mesmo_conteudo(payload) => Repasse::JaTinha,
            Some((_, versao)) if ja.is_none_or(|(_, _, versao_local)| *versao > versao_local) => Repasse::Conflito,
            _ => {
                crate::outbox::enfileirar(&tx, operacao, agora)?;
                Repasse::Aplicada
            }
        };
        let versao_local: i64 = tx
            .query_row(
                "SELECT versao FROM outbox WHERE chave_idempotencia = ?1",
                [&operacao.chave_idempotencia],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        tx.execute(
            "INSERT INTO p2p_repasse (device_id, chave_idempotencia, criado_remoto, versao_remota, recebido_em, versao_local)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (device_id, chave_idempotencia) DO UPDATE SET
                 criado_remoto = excluded.criado_remoto, versao_remota = excluded.versao_remota,
                 recebido_em = excluded.recebido_em, versao_local = excluded.versao_local",
            params![device_id, operacao.chave_idempotencia, criado_remoto, versao_remota, agora, versao_local],
        )?;
        tx.commit()?;
        Ok(resultado)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::apoio::BancoTeste;

    fn par(id_letra: char, chave: u8) -> ParConfiavel {
        ParConfiavel {
            device_id: std::iter::repeat_n(id_letra, 32).collect(),
            chave_publica: [chave; 32],
            nome: "A12 de teste".into(),
            pareado_em: 10,
            epoca: "e".repeat(32),
        }
    }

    fn chamada(chave: &str, valor: u32) -> OperacaoRemota {
        OperacaoRemota {
            chave_idempotencia: chave.into(),
            plataforma: ordoc_core::Plataforma::DiarioClasse,
            tipo: "nota".into(),
            payload: serde_json::json!({"valor": valor}),
        }
    }

    #[test]
    fn repasse_aplica_so_versao_mais_nova_e_so_de_par() {
        use Repasse::{Aplicada, Conflito, JaTinha};
        let t = BancoTeste::novo();
        let b = &t.banco;
        let p = par('a', 7);
        assert!(matches!(b.receber_repasse(&p.device_id, 100, 1, &chamada("dc:x", 1)), Err(StorageError::ParNaoPareado)));
        b.gravar_par(&p).unwrap();
        assert_eq!(b.receber_repasse(&p.device_id, 100, 1, &chamada("dc:x", 1)).unwrap(), Aplicada);
        // reenvio da mesma versão (confirmação perdida) e versão velha: nada muda
        assert_eq!(b.receber_repasse(&p.device_id, 100, 1, &chamada("dc:x", 9)).unwrap(), JaTinha);
        assert_eq!(b.receber_repasse(&p.device_id, 100, 3, &chamada("dc:x", 3)).unwrap(), Aplicada);
        assert_eq!(b.receber_repasse(&p.device_id, 100, 2, &chamada("dc:x", 2)).unwrap(), JaTinha);
        // item recriado no outro aparelho depois de limpo (criado mais novo, versão 1): passa
        assert_eq!(b.receber_repasse(&p.device_id, 200, 1, &chamada("dc:x", 4)).unwrap(), Aplicada);
        let itens = b.listar_outbox(None).unwrap();
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].operacao.payload, serde_json::json!({"valor": 4}));
        assert!(matches!(b.receber_repasse(&p.device_id, 300, 0, &chamada("dc:x", 5)), Err(StorageError::ParInvalido(_))));
        // o professor corrige AQUI: o repasse seguinte do celular não sobrescreve
        b.enfileirar(&chamada("dc:x", 7)).unwrap();
        assert_eq!(b.receber_repasse(&p.device_id, 300, 1, &chamada("dc:x", 8)).unwrap(), Conflito);
        assert_eq!(b.listar_outbox(None).unwrap()[0].operacao.payload, serde_json::json!({"valor": 7}));
        // mesmo conteúdo que já está aqui (ex.: já foi ao portal): nada volta à fila
        let it = b.listar_outbox(None).unwrap().remove(0);
        b.reservar_lote(5).unwrap();
        b.marcar_sincronizado(it.id, it.versao).unwrap();
        assert_eq!(b.receber_repasse(&p.device_id, 400, 1, &chamada("dc:x", 7)).unwrap(), JaTinha);
        assert_eq!(b.listar_outbox(None).unwrap()[0].status, ordoc_core::StatusSincronizacao::Synced);
        // item que nasceu aqui e o celular manda outro conteúdo: conflito, fica o daqui
        b.enfileirar(&chamada("dc:y", 1)).unwrap();
        assert_eq!(b.receber_repasse(&p.device_id, 100, 1, &chamada("dc:y", 2)).unwrap(), Conflito);
        // despareou: o registro do repasse vai junto
        assert!(b.remover_par(&p.device_id).unwrap());
        b.gravar_par(&p).unwrap();
        assert_eq!(b.receber_repasse(&p.device_id, 100, 1, &chamada("dc:z", 6)).unwrap(), Aplicada);
    }

    #[test]
    fn grava_lista_e_remove_par() {
        let t = BancoTeste::novo();
        t.banco.gravar_par(&par('a', 7)).unwrap();
        t.banco.gravar_par(&par('b', 8)).unwrap();
        assert_eq!(t.banco.listar_pares().unwrap().len(), 2);
        assert_eq!(t.banco.obter_par(&"a".repeat(32)).unwrap().unwrap().chave_publica, [7; 32]);
        assert!(t.banco.remover_par(&"a".repeat(32)).unwrap());
        assert!(!t.banco.remover_par(&"a".repeat(32)).unwrap());
        assert!(t.banco.obter_par(&"a".repeat(32)).unwrap().is_none());
    }

    #[test]
    fn recusa_id_ou_nome_invalido() {
        let t = BancoTeste::novo();
        let mut p = par('a', 1);
        p.device_id = "curto".into();
        assert!(t.banco.gravar_par(&p).is_err());
        let mut p = par('a', 1);
        p.device_id = "A".repeat(32);
        assert!(t.banco.gravar_par(&p).is_err(), "maiúscula daria dois ids para o mesmo aparelho");
        let mut p = par('a', 1);
        p.nome = "x\u{7}y".into();
        assert!(t.banco.gravar_par(&p).is_err());
        let mut p = par('a', 1);
        p.nome = "n".repeat(41);
        assert!(t.banco.gravar_par(&p).is_err());
        let mut p = par('a', 1);
        p.epoca = "E".repeat(32);
        assert!(t.banco.gravar_par(&p).is_err(), "época fora do formato");
    }

    #[test]
    fn seq_enviado_sobe_e_recebido_so_aceita_maior() {
        let t = BancoTeste::novo();
        let p = par('c', 3);
        t.banco.gravar_par(&p).unwrap();
        let (id, ep) = (p.device_id.as_str(), p.epoca.as_str());
        assert_eq!(t.banco.proximo_seq_enviado(id, ep).unwrap(), 1);
        assert_eq!(t.banco.proximo_seq_enviado(id, ep).unwrap(), 2);
        assert_eq!(t.banco.ultimo_seq(id, DirecaoSeq::Enviado).unwrap(), 2);
        assert!(!t.banco.aceitar_seq_recebido(id, ep, 0).unwrap());
        assert!(t.banco.aceitar_seq_recebido(id, ep, 5).unwrap());
        assert!(!t.banco.aceitar_seq_recebido(id, ep, 5).unwrap(), "repetido");
        assert!(!t.banco.aceitar_seq_recebido(id, ep, 3).unwrap(), "atrasado");
        assert!(t.banco.aceitar_seq_recebido(id, ep, 9).unwrap(), "pular números vale (quadro perdido)");
        assert_eq!(t.banco.ultimo_seq(id, DirecaoSeq::Recebido).unwrap(), 9);
        assert!(t.banco.aceitar_seq_recebido(id, ep, u64::MAX).is_err());
    }

    #[test]
    fn par_inexistente_ou_de_outra_epoca_nao_ganha_numero() {
        let t = BancoTeste::novo();
        let p = par('f', 4);
        let (id, ep) = (p.device_id.as_str(), p.epoca.as_str());
        assert!(matches!(t.banco.proximo_seq_enviado(id, ep), Err(StorageError::ParNaoPareado)));
        assert!(matches!(t.banco.aceitar_seq_recebido(id, ep, 1), Err(StorageError::ParNaoPareado)));
        t.banco.gravar_par(&p).unwrap();
        let outra = "0".repeat(32);
        assert!(matches!(t.banco.proximo_seq_enviado(id, &outra), Err(StorageError::ParNaoPareado)));
        assert!(matches!(t.banco.aceitar_seq_recebido(id, &outra, 1), Err(StorageError::ParNaoPareado)));
        t.banco.remover_par(id).unwrap();
        let orfas: i64 = t.banco.conn.query_row("SELECT count(*) FROM p2p_seq", [], |r| r.get(0)).unwrap();
        assert_eq!(orfas, 0, "nenhuma linha órfã depois de despareado");
    }

    #[test]
    fn remover_trocar_chave_ou_parear_de_novo_zeram_os_numeros() {
        let t = BancoTeste::novo();
        let p = par('d', 1);
        let id = p.device_id.as_str();
        t.banco.gravar_par(&p).unwrap();
        t.banco.proximo_seq_enviado(id, &p.epoca).unwrap();
        t.banco.aceitar_seq_recebido(id, &p.epoca, 4).unwrap();
        t.banco.gravar_par(&ParConfiavel { nome: "Outro nome".into(), ..p.clone() }).unwrap();
        assert_eq!(t.banco.ultimo_seq(id, DirecaoSeq::Recebido).unwrap(), 4, "só o nome mudou");
        t.banco.gravar_par(&ParConfiavel { chave_publica: [2; 32], ..p.clone() }).unwrap();
        assert_eq!(t.banco.ultimo_seq(id, DirecaoSeq::Recebido).unwrap(), 0, "chave nova");
        t.banco.aceitar_seq_recebido(id, &p.epoca, 4).unwrap();
        let de_novo = ParConfiavel { epoca: "1".repeat(32), ..p.clone() };
        t.banco.gravar_par(&de_novo).unwrap();
        assert_eq!(t.banco.ultimo_seq(id, DirecaoSeq::Recebido).unwrap(), 0, "pareado de novo (banco recriado)");
        assert!(t.banco.aceitar_seq_recebido(id, &de_novo.epoca, 1).unwrap(), "recomeça do 1 sem ficar travado");
        t.banco.remover_par(id).unwrap();
        assert_eq!(t.banco.ultimo_seq(id, DirecaoSeq::Recebido).unwrap(), 0);
    }

    #[test]
    fn debug_do_par_nao_mostra_a_chave() {
        let texto = format!("{:?}", par('e', 0xAB));
        assert!(!texto.contains("171") && !texto.contains("chave_publica"), "{texto}");
    }
}
