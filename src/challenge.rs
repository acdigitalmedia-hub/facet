//! F1 challenge codes use numeric fields so the whole code can be entered on a gamepad.
//! Keep these IDs stable. Change the prefix when changing the rules or field meanings.
use facet_core::{bot::Skill, data::{Balance, MapDef}, game::{Contest, Game, Mutator}, race::{Rival, MAX_RIVALS, RIVAL_SKILLS}};

const MAPS: [&str; 10] = ["Crossroads", "The Coil", "Hourglass", "Shattered Lakes", "Serpent Pass", "Riverbend", "The Crucible", "Frozen Crossing", "Red Canyon", "Four Chambers"];

#[derive(Debug, PartialEq)]
pub struct Rules {
    pub map: usize,
    pub diff: usize,
    pub length: u32,
    pub draft: bool,
    pub mutators: Vec<Mutator>,
    pub contest: Contest,
    pub lineup: Vec<Skill>,
}

pub fn code(g: &Game, rivals: &[Rival]) -> Option<String> {
    if g.map.custom || g.expedition.is_some() { return None; }
    let map = MAPS.iter().position(|&name| name == g.map.name)?;
    let rules = Rules { map, diff: g.diff, length: g.length, draft: g.draft, mutators: g.mutators.clone(),
        contest: g.contest, lineup: rivals.iter().map(|r| r.skill).collect() };
    Some(rules.encode(g.run_seed?))
}

impl Rules {
    fn encode(&self, seed: u64) -> String {
        let mask: u32 = Mutator::ALL.iter().enumerate().filter(|(_, m)| self.mutators.contains(m)).map(|(i, _)| 1 << i).sum();
        let mode = Contest::ALL.iter().position(|&c| c == self.contest).unwrap();
        let mut field = String::new();
        for skill in &self.lineup {
            let id = RIVAL_SKILLS.iter().position(|s| s == skill).unwrap();
            field.push((b'1' + id as u8) as char);
        }
        if field.is_empty() { field.push('0'); }
        format!("F1-{seed}-{}-{}-{}-{mask}-{}-{mode}-{field}", self.map, self.diff, self.length, self.draft as u8)
    }
}

/// A bare seed preserves current choices. A full challenge replaces all choices atomically.
pub fn parse(text: &str, bal: &Balance, maps: &[MapDef]) -> Result<(u64, Option<Rules>), &'static str> {
    let text = text.trim();
    if text.is_empty() || text.len() > 64 { return Err("Enter a seed or an F1 challenge code."); }
    if text.bytes().all(|b| b.is_ascii_digit()) {
        return text.parse().map(|n| (n, None)).map_err(|_| "Seed is too large.");
    }
    let fields = text.split('-').collect::<Vec<_>>();
    let [version, seed, map, diff, len, mask, draft, contest, field] = fields.as_slice() else {
        return Err("Enter a number or the entire F1 code.");
    };
    if !version.eq_ignore_ascii_case("F1") { return Err("This challenge needs a different rules version."); }
    let invalid = "Invalid challenge settings.";
    let seed = seed.parse::<u64>().map_err(|_| invalid)?;
    let name = MAPS.get(map.parse::<usize>().map_err(|_| invalid)?).ok_or(invalid)?;
    let map = maps.iter().position(|m| !m.custom && m.name == *name).ok_or("Map is unavailable.")?;
    let diff = diff.parse::<usize>().map_err(|_| invalid)?;
    let length = len.parse::<u32>().map_err(|_| invalid)?;
    let mask = mask.parse::<u32>().map_err(|_| invalid)?;
    let draft = match *draft { "1" => true, "0" => false, _ => return Err(invalid) };
    let contest = *Contest::ALL.get(contest.parse::<usize>().map_err(|_| invalid)?).ok_or(invalid)?;
    if diff >= bal.difficulties.len() || !bal.allows_length(length) || mask >> Mutator::ALL.len() != 0
        || (contest == Contest::LastStanding && length != bal.wave_count())
        || (bal.rush(length).is_some() && *field != "0") {
        return Err(invalid);
    }
    let mutators = Mutator::ALL.into_iter().enumerate().filter_map(|(i, m)| (mask & (1 << i) != 0).then_some(m)).collect();
    if field.is_empty() || field.len() > MAX_RIVALS { return Err(invalid); }
    let mut lineup = vec![];
    if *field != "0" {
        for b in field.bytes() {
            let index = b.checked_sub(b'1').ok_or(invalid)? as usize;
            lineup.push(*RIVAL_SKILLS.get(index).ok_or(invalid)?);
        }
    } else if contest != Contest::Showdown {
        return Err(invalid);
    }
    Ok((seed, Some(Rules { map, diff, length, draft, mutators, contest, lineup })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_blitz_reproduces_rivals_and_every_offer() {
        let bal = Balance::load().0;
        let maps = MapDef::load_all().0;
        let text = "F1-9427-0-0-10-0-1-0-1234";
        let (seed, rules) = parse(text, &bal, &maps).unwrap();
        let rules = rules.unwrap();
        let mut g = Game::with_options(bal, maps[rules.map].clone(), rules.diff, rules.length, rules.mutators, Some(seed));
        g.draft = rules.draft;
        g.set_contest(rules.contest);
        let rivals = facet_core::race::field(&g, &rules.lineup, seed);
        assert_eq!(code(&g, &rivals).as_deref(), Some(text));
        assert_eq!(rules.lineup, RIVAL_SKILLS);
        let mut other = rivals[0].game().unwrap().sim_copy();
        for _ in 0..5 {
            let hand = g.draft_offers().unwrap();
            assert_eq!(other.draft_offers().unwrap(), hand);
            let cell = (0..g.grid.len()).map(|i| g.cell_of(i)).find(|&c| g.can_place(c).is_ok()).unwrap();
            other.cycle_draft(1);
            other.place(cell);
            g.place(cell);
        }
        assert_eq!(code(&g, &rivals).as_deref(), Some(text));
    }

    #[test]
    fn challenge_round_trip_and_validation() {
        let bal = Balance::load().0;
        let maps = MapDef::load_all().0;
        let r = Rules { map: 2, diff: 1, length: 10, draft: true, mutators: vec![Mutator::Horde,Mutator::Haste],
            contest: Contest::Race, lineup: vec![Skill::Mazer,Skill::Expert,Skill::Expert] };
        assert_eq!(parse(&r.encode(u64::MAX), &bal, &maps), Ok((u64::MAX,Some(r))));
        assert_eq!(parse(" 123 ", &bal, &maps), Ok((123,None)));
        for bad in ["", "F1-1-2", "F2-1-0-0-20-0-0-0-0","F1-1-0-0-20-128-0-0-0","F1-1-10-0-20-0-0-0-0",
                    "F1-1-0-0-10-0-0-1-1","F1-1-0-0-20-0-1-0-5","F1-1-0-0-20-0-1-0-111111", "F1-1-0-0-20-0-1-2-0", "F1-1-0-0-7-0-0-0-1"] {
            assert!(parse(bad,&bal,&maps).is_err(),"{bad}");
        }
    }
}
