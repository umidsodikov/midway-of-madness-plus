// Reads one Midway of Madness replay at its last tick: difficulty, round reached, and for each player the hero,
// souvenirs (relics) and socketed augments. Player names and Steam ids in the replay are never read or kept.
use source2_demo::prelude::*;

#[derive(Default, Debug, Clone)]
pub struct PlayerOut { pub hero: i64, pub souvs: Vec<String>, pub augs: Vec<(String, i64)>, pub items: Vec<(String, Vec<String>)> }
#[derive(Default, Debug, Clone)]
pub struct ReplayOut { pub diff: i64, pub round: i64, pub players: Vec<PlayerOut>, pub winner: i64, pub dur: i64 }   // v38: winner 2 = the players (Radiant), dur in seconds

fn flt(e: &Entity, name: &str) -> Option<f64> { match e.get_property(name).ok()? { FieldValue::Float(v) => Some(*v as f64), _ => None } }
fn num(e: &Entity, name: &str) -> Option<i64> {
    match e.get_property(name).ok()? {
        FieldValue::Signed8(v) => Some(*v as i64), FieldValue::Signed16(v) => Some(*v as i64),
        FieldValue::Signed32(v) => Some(*v as i64), FieldValue::Signed64(v) => Some(*v),
        FieldValue::Unsigned8(v) => Some(*v as i64), FieldValue::Unsigned16(v) => Some(*v as i64),
        FieldValue::Unsigned32(v) => Some(*v as i64), FieldValue::Unsigned64(v) => Some(*v as i64),
        FieldValue::Boolean(b) => Some(*b as i64), _ => None,
    }
}

#[derive(Default)]
struct Reader { out: Option<ReplayOut>, ever: Vec<(i64, String)> }

#[observer]
#[uses_entities]
#[uses_string_tables]
impl Reader {
    // every souvenir handed out during the run, with its player (some are used up or swapped before the end)
    #[on_entity]
    fn ent(&mut self, ctx: &Context, ev: EntityEvents, e: &Entity) -> ObserverResult {
        if !matches!(ev, EntityEvents::Created) || !e.class().name().contains("DarkCarnival_Relic") { return Ok(()); }
        let n = match (num(e, "m_pEntity.m_nameStringTableIndex"), ctx.string_tables().get_by_name("EntityNames").ok()) {
            (Some(i), Some(t)) if i >= 0 => t.get_row_by_index(i as usize).map(|r| r.key().to_string()).unwrap_or_default(), _ => String::new() };
        if let Some(pid) = num(e, "m_iPlayerOwnerID") { if !n.is_empty() { self.ever.push((pid, n)); } }
        Ok(())
    }
    #[on_stop]
    fn stop(&mut self, ctx: &Context) -> ObserverResult {
        let names = ctx.string_tables().get_by_name("EntityNames").ok();
        let name_of = |e: &Entity| -> String {
            match (num(e, "m_pEntity.m_nameStringTableIndex"), names) {
                (Some(i), Some(t)) if i >= 0 => t.get_row_by_index(i as usize).map(|r| r.key().to_string()).unwrap_or_default(),
                _ => String::new(),
            }
        };
        let mut o = ReplayOut::default();
        let ents = ctx.entities();
        if let Ok(g) = ents.get_by_class_name("CDOTAGamerulesProxy") { o.diff = num(g, "m_pGameRules.m_nCustomGameDifficulty").unwrap_or(-1); o.winner = num(g, "m_pGameRules.m_nGameWinner").unwrap_or(0);
            if let (Some(a), Some(b)) = (flt(g, "m_pGameRules.m_flGameStartTime"), flt(g, "m_pGameRules.m_flGameEndTime")) { if b > a && a > 0.0 { o.dur = (b - a) as i64; } } }
        let pr = ents.get_by_class_name("CDOTA_PlayerResource").ok();
        let gm = ents.get_by_class_name("CDOTA_DarkCarnival_GameMode").ok();
        if let Some(g) = gm { o.round = num(g, "m_nCurrentRoundNumber").unwrap_or(0); }
        for i in 0..4usize {
            let hero = pr.and_then(|p| num(p, &format!("m_vecPlayerTeamData.{:04}.m_nSelectedHeroID", i))).unwrap_or(0);
            // kept even when empty so a player's index stays their player id
            let mut p = PlayerOut { hero, ..Default::default() };
            if let Some(g) = gm {
                for k in 0..12usize {
                    let Some(h) = num(g, &format!("m_vecPlayerData.{:04}.m_vecRelics.{:04}.m_hRelic", i, k)) else { break };
                    if let Ok(e) = ents.get_by_handle(h as usize) { let n = name_of(e); if !n.is_empty() { p.souvs.push(n); } }
                }
            }
            o.players.push(p);
        }
        // socketed augments, item by item: the affix manager lists each item with sockets and what sits in each socket.
        // An entity slot can be reused, so an augment counts only when it belongs to the item's own player.
        if let Ok(am) = ents.get_by_class_name("CDOTA_DarkCarnival_AffixManager") {
            for n in 0..64usize {
                let Some(h) = num(am, &format!("m_vecItemState.{:04}.m_hItem", n)) else { continue };
                let Ok(it) = ents.get_by_handle(h as usize) else { continue };
                let iname = name_of(it); let ipid = num(it, "m_iPlayerOwnerID").unwrap_or(-1);
                if iname.is_empty() || ipid < 0 { continue; }
                let mut socks = Vec::new();
                for k in 0..8usize {
                    let Some(ah) = num(am, &format!("m_vecItemState.{:04}.m_vecSocketState.{:04}.m_hAffix", n, k)) else { continue };
                    let Ok(a) = ents.get_by_handle(ah as usize) else { continue };
                    if num(a, "m_iPlayerOwnerID") != Some(ipid) { continue; }
                    let an = name_of(a); if an.is_empty() { continue; }
                    socks.push((an, num(a, "m_iLevel").unwrap_or(1)));
                }
                // owner ids are 0, 2, 4, 6 for players 0..3 (checked on four replays against the souvenirs each player held)
                if let Some(p) = o.players.get_mut((ipid / 2) as usize) {
                    p.items.push((iname, socks.iter().map(|x| x.0.clone()).collect()));
                    p.augs.extend(socks);
                }
            }
        }
        for (pid, n) in &self.ever { if let Some(p) = o.players.get_mut((*pid / 2) as usize) { if !p.souvs.contains(n) { p.souvs.push(n.clone()); } } }
        self.out = Some(o);
        Ok(())
    }
}

/// Decompresses (zstd or bzip2) and reads a replay file.
pub fn read(raw: &[u8]) -> Result<ReplayOut, String> {
    let data = if raw.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        let mut d = ruzstd::decoding::StreamingDecoder::new(raw).map_err(|e| e.to_string())?; let mut v = Vec::new();
        std::io::Read::read_to_end(&mut d, &mut v).map_err(|e| e.to_string())?; v
    } else if raw.starts_with(b"BZh") {
        let mut d = bzip2::read::BzDecoder::new(raw); let mut v = Vec::new();
        std::io::Read::read_to_end(&mut d, &mut v).map_err(|e| e.to_string())?; v
    } else { raw.to_vec() };
    let mut parser = Parser::new(&data).map_err(|e| e.to_string())?;
    let r = parser.register_observer::<Reader>();
    parser.run_to_end().map_err(|e| e.to_string())?;
    let o = r.borrow().out.clone(); o.ok_or_else(|| "no end state".into())
}
