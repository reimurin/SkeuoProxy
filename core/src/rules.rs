use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;

pub const DEFAULT_MAIN_GROUP: &str = "Selected Node";
const DEFAULT_RULES_TXT: &str = include_str!("../assets/default_rules.txt");
const CN_IPV4_TXT: &str = include_str!("../assets/cn_ipv4.txt");

#[derive(Debug, Clone)]
struct Cidr4 {
    net: u32,
    mask: u32,
    raw: String,
    target: String,
}

#[derive(Debug, Clone)]
struct Cidr6 {
    net: u128,
    mask: u128,
    raw: String,
    target: String,
}

/// Lightweight, dynamic Clash-style rule engine for iOS 6 (512MB RAM friendly).
#[derive(Debug, Clone)]
pub struct RuleEngine {
    domains: HashMap<String, String>,
    suffixes: HashMap<String, String>,
    keywords: Vec<(String, String)>,
    cidrs4: Vec<Cidr4>,
    cidrs6: Vec<Cidr6>,
    cn_ranges4: Vec<(u32, u32)>,
    match_target: String,
    pub group_order: Vec<String>,
    pub group_counts: HashMap<String, usize>,
    pub group_bindings: HashMap<String, String>,
    pub custom_rules: Vec<String>,
    rules_path: String,
    bindings_path: String,
}

impl RuleEngine {
    pub fn load_default(rules_path: &str, bindings_path: &str) -> Self {
        let mut engine = Self {
            domains: HashMap::new(),
            suffixes: HashMap::new(),
            keywords: Vec::new(),
            cidrs4: Vec::new(),
            cidrs6: Vec::new(),
            cn_ranges4: load_cn_ipv4_ranges(),
            match_target: "Others".to_string(),
            group_order: Vec::new(),
            group_counts: HashMap::new(),
            group_bindings: HashMap::new(),
            custom_rules: Vec::new(),
            rules_path: rules_path.to_string(),
            bindings_path: bindings_path.to_string(),
        };

        if Path::new(rules_path).exists() {
            if let Ok(txt) = fs::read_to_string(rules_path) {
                engine.ingest_text(&txt, false);
            }
        } else {
            engine.ingest_text(DEFAULT_RULES_TXT, false);
        }

        engine.ensure_default_bindings();
        engine.load_bindings();
        engine
    }

    pub fn ensure_default_bindings(&mut self) {
        self.ensure_group(DEFAULT_MAIN_GROUP);
        self.ensure_group("DIRECT");
        self.ensure_group("Others");
        let order = self.group_order.clone();
        for g in order {
            self.group_bindings.entry(g.clone()).or_insert_with(|| {
                match g.as_str() {
                    "DIRECT" => "DIRECT".to_string(),
                    DEFAULT_MAIN_GROUP => "".to_string(), // empty => active node
                    _ => DEFAULT_MAIN_GROUP.to_string(),
                }
            });
        }
    }

    fn ensure_group(&mut self, name: &str) {
        if !name.is_empty() && !self.group_order.iter().any(|g| g == name) {
            self.group_order.push(name.to_string());
        }
    }

    /// Parse either flat rule lines (`TYPE,VALUE,GROUP`) or a Clash YAML `rules:` block.
    pub fn ingest_text(&mut self, text: &str, record_custom: bool) -> usize {
        let mut added = 0usize;
        let has_yaml_rules = text.lines().any(|l| l.trim() == "rules:");
        let mut in_rules = !has_yaml_rules;

        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if has_yaml_rules {
                if line == "rules:" {
                    in_rules = true;
                    continue;
                }
                if in_rules && !raw.starts_with(' ') && !raw.starts_with('\t') && !line.starts_with('-') && line.contains(':') {
                    break;
                }
                if !in_rules {
                    continue;
                }
            }
            let cleaned = line.strip_prefix("- ").map(str::trim).unwrap_or(line);
            if self.add_rule_line(cleaned, record_custom) {
                added += 1;
            }
        }
        self.ensure_default_bindings();
        added
    }

    pub fn add_rule_line(&mut self, line: &str, record_custom: bool) -> bool {
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() < 2 {
            return false;
        }
        let rtype = parts[0].to_ascii_uppercase();
        let normalize_target = |t: &str| -> String {
            if t.eq_ignore_ascii_case("direct") {
                "DIRECT".to_string()
            } else if t.eq_ignore_ascii_case("reject") {
                "REJECT".to_string()
            } else {
                t.to_string()
            }
        };

        let ok = match rtype.as_str() {
            "MATCH" => {
                let target = normalize_target(parts[1]);
                self.match_target = target.clone();
                self.ensure_group(&target);
                *self.group_counts.entry(target).or_insert(0) += 1;
                true
            }
            "DOMAIN" if parts.len() >= 3 => {
                let val = parts[1].to_ascii_lowercase();
                let target = normalize_target(parts[2]);
                self.domains.insert(val, target.clone());
                self.ensure_group(&target);
                *self.group_counts.entry(target).or_insert(0) += 1;
                true
            }
            "DOMAIN-SUFFIX" if parts.len() >= 3 => {
                let val = parts[1].trim_start_matches('.').to_ascii_lowercase();
                let target = normalize_target(parts[2]);
                self.suffixes.insert(val, target.clone());
                self.ensure_group(&target);
                *self.group_counts.entry(target).or_insert(0) += 1;
                true
            }
            "DOMAIN-KEYWORD" if parts.len() >= 3 => {
                let val = parts[1].to_ascii_lowercase();
                let target = normalize_target(parts[2]);
                self.keywords.push((val, target.clone()));
                self.ensure_group(&target);
                *self.group_counts.entry(target).or_insert(0) += 1;
                true
            }
            "IP-CIDR" if parts.len() >= 3 => {
                if let Some((net, mask)) = parse_cidr4(parts[1]) {
                    let target = normalize_target(parts[2]);
                    self.cidrs4.push(Cidr4 { net, mask, raw: parts[1].to_string(), target: target.clone() });
                    self.ensure_group(&target);
                    *self.group_counts.entry(target).or_insert(0) += 1;
                    true
                } else {
                    false
                }
            }
            "IP-CIDR6" if parts.len() >= 3 => {
                if let Some((net, mask)) = parse_cidr6(parts[1]) {
                    let target = normalize_target(parts[2]);
                    self.cidrs6.push(Cidr6 { net, mask, raw: parts[1].to_string(), target: target.clone() });
                    self.ensure_group(&target);
                    *self.group_counts.entry(target).or_insert(0) += 1;
                    true
                } else {
                    false
                }
            }
            _ => false,
        };

        if ok && record_custom {
            self.custom_rules.push(line.to_string());
            self.save_rules();
        }
        ok
    }

    pub fn recompute_counts(&mut self) {
        self.group_counts.clear();
        for t in self.domains.values() {
            *self.group_counts.entry(t.clone()).or_insert(0) += 1;
        }
        for t in self.suffixes.values() {
            *self.group_counts.entry(t.clone()).or_insert(0) += 1;
        }
        for (_, t) in &self.keywords {
            *self.group_counts.entry(t.clone()).or_insert(0) += 1;
        }
        for c in &self.cidrs4 {
            *self.group_counts.entry(c.target.clone()).or_insert(0) += 1;
        }
        for c in &self.cidrs6 {
            *self.group_counts.entry(c.target.clone()).or_insert(0) += 1;
        }
        *self.group_counts.entry(self.match_target.clone()).or_insert(0) += 1;
    }

    pub fn rules_for_group(&self, group: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (k, v) in &self.domains {
            if v == group {
                out.push(format!("DOMAIN,{},{}", k, v));
            }
        }
        for (k, v) in &self.suffixes {
            if v == group {
                out.push(format!("DOMAIN-SUFFIX,{},{}", k, v));
            }
        }
        for (k, v) in &self.keywords {
            if v == group {
                out.push(format!("DOMAIN-KEYWORD,{},{}", k, v));
            }
        }
        for c in &self.cidrs4 {
            if c.target == group {
                out.push(format!("IP-CIDR,{},{}", c.raw, c.target));
            }
        }
        for c in &self.cidrs6 {
            if c.target == group {
                out.push(format!("IP-CIDR6,{},{}", c.raw, c.target));
            }
        }
        if self.match_target == group {
            out.push(format!("MATCH,{}", self.match_target));
        }
        out.sort();
        out
    }

    pub fn delete_rule_line(&mut self, line: &str) -> bool {
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() < 3 {
            return false;
        }
        let rtype = parts[0].to_ascii_uppercase();
        let val = parts[1];
        let target = parts[2];
        let removed = match rtype.as_str() {
            "DOMAIN" => {
                let key = val.to_ascii_lowercase();
                if self.domains.get(&key).map(|s| s == target).unwrap_or(false) {
                    self.domains.remove(&key).is_some()
                } else {
                    false
                }
            }
            "DOMAIN-SUFFIX" => {
                let key = val.trim_start_matches('.').to_ascii_lowercase();
                if self.suffixes.get(&key).map(|s| s == target).unwrap_or(false) {
                    self.suffixes.remove(&key).is_some()
                } else {
                    false
                }
            }
            "DOMAIN-KEYWORD" => {
                let key = val.to_ascii_lowercase();
                let before = self.keywords.len();
                self.keywords.retain(|(k, t)| !(k == &key && t == target));
                self.keywords.len() < before
            }
            "IP-CIDR" => {
                let before = self.cidrs4.len();
                self.cidrs4.retain(|c| !(c.raw == val && c.target == target));
                self.cidrs4.len() < before
            }
            "IP-CIDR6" => {
                let before = self.cidrs6.len();
                self.cidrs6.retain(|c| !(c.raw == val && c.target == target));
                self.cidrs6.len() < before
            }
            _ => false,
        };
        if removed {
            self.custom_rules.retain(|r| r.trim() != line.trim());
            self.recompute_counts();
            self.save_rules();
        }
        removed
    }

    pub fn save_rules(&self) {
        let mut lines = Vec::with_capacity(self.total_rules());
        for (k, v) in &self.domains {
            lines.push(format!("DOMAIN,{},{}", k, v));
        }
        for (k, v) in &self.suffixes {
            lines.push(format!("DOMAIN-SUFFIX,{},{}", k, v));
        }
        for (k, v) in &self.keywords {
            lines.push(format!("DOMAIN-KEYWORD,{},{}", k, v));
        }
        for c in &self.cidrs4 {
            lines.push(format!("IP-CIDR,{},{}", c.raw, c.target));
        }
        for c in &self.cidrs6 {
            lines.push(format!("IP-CIDR6,{},{}", c.raw, c.target));
        }
        lines.sort();
        lines.push(format!("MATCH,{}", self.match_target));
        let _ = fs::write(&self.rules_path, lines.join("\n") + "\n");
    }

    pub fn replace_with_imported(&mut self, text: &str) -> Result<usize, String> {
        let mut next = Self {
            domains: HashMap::new(),
            suffixes: HashMap::new(),
            keywords: Vec::new(),
            cidrs4: Vec::new(),
            cidrs6: Vec::new(),
            cn_ranges4: self.cn_ranges4.clone(),
            match_target: "Others".to_string(),
            group_order: Vec::new(),
            group_counts: HashMap::new(),
            group_bindings: self.group_bindings.clone(),
            custom_rules: Vec::new(),
            rules_path: self.rules_path.clone(),
            bindings_path: self.bindings_path.clone(),
        };
        let count = next.ingest_text(text, false);
        if count == 0 {
            return Err("no valid routing rules found".to_string());
        }
        // Always ensure private LAN stays direct
        for lan in [
            "IP-CIDR,127.0.0.0/8,DIRECT",
            "IP-CIDR,10.0.0.0/8,DIRECT",
            "IP-CIDR,172.16.0.0/12,DIRECT",
            "IP-CIDR,192.168.0.0/16,DIRECT",
        ] {
            next.add_rule_line(lan, false);
        }
        *self = next;
        let _ = fs::write(&self.rules_path, text);
        Ok(count)
    }

    pub fn match_group(&self, host: &str) -> &str {
        let h = host.trim_end_matches('.').to_ascii_lowercase();

        if let Ok(ip4) = h.parse::<Ipv4Addr>() {
            let v = u32::from(ip4);
            for c in &self.cidrs4 {
                if (v & c.mask) == c.net {
                    return &c.target;
                }
            }
            if self.is_cn_ipv4_u32(v) {
                return "DIRECT";
            }
            return &self.match_target;
        }
        if let Ok(ip6) = h.parse::<Ipv6Addr>() {
            let v = u128::from(ip6);
            for c in &self.cidrs6 {
                if (v & c.mask) == c.net {
                    return &c.target;
                }
            }
            return &self.match_target;
        }

        if let Some(g) = self.domains.get(&h) {
            return g;
        }
        let mut s = h.as_str();
        loop {
            if let Some(g) = self.suffixes.get(s) {
                return g;
            }
            match s.split_once('.') {
                Some((_, rest)) => s = rest,
                None => break,
            }
        }
        for (kw, g) in &self.keywords {
            if h.contains(kw) {
                return g;
            }
        }
        &self.match_target
    }

    /// Resolve a matched group name through group bindings to a final action:
    /// `"DIRECT"`, `"REJECT"`, or a node name/id (or `""` meaning default active node).
    pub fn resolve_action(&self, group: &str) -> String {
        let mut cur = group.to_string();
        let mut visited = HashSet::new();
        for _ in 0..6 {
            if cur.eq_ignore_ascii_case("DIRECT") {
                return "DIRECT".to_string();
            }
            if cur.eq_ignore_ascii_case("REJECT") {
                return "REJECT".to_string();
            }
            if !visited.insert(cur.clone()) {
                return "".to_string();
            }
            match self.group_bindings.get(&cur) {
                Some(next) if next.is_empty() => return "".to_string(),
                Some(next) => cur = next.clone(),
                None => return cur,
            }
        }
        "".to_string()
    }

    pub fn set_binding(&mut self, group: &str, target: &str) {
        self.ensure_group(group);
        self.group_bindings.insert(group.to_string(), target.to_string());
        self.save_bindings();
    }

    pub fn save_bindings(&self) {
        let mut out = String::new();
        for g in &self.group_order {
            if let Some(t) = self.group_bindings.get(g) {
                out.push_str(&format!("{}={}\n", g, t));
            }
        }
        let _ = fs::write(&self.bindings_path, out);
    }

    pub fn load_bindings(&mut self) {
        if let Ok(txt) = fs::read_to_string(&self.bindings_path) {
            for ln in txt.lines() {
                if let Some((g, t)) = ln.split_once('=') {
                    self.ensure_group(g.trim());
                    self.group_bindings.insert(g.trim().to_string(), t.trim().to_string());
                }
            }
        }
    }

    pub fn cn_ip_count(&self) -> usize {
        self.cn_ranges4.len()
    }

    pub fn is_cn_ipv4_u32(&self, v: u32) -> bool {
        // Ranges are sorted, merged, and non-overlapping: O(log N) <= 13 comparisons.
        let idx = self.cn_ranges4.partition_point(|&(start, _)| start <= v);
        if idx == 0 {
            return false;
        }
        v <= self.cn_ranges4[idx - 1].1
    }

    pub fn total_rules(&self) -> usize {
        self.domains.len() + self.suffixes.len() + self.keywords.len() + self.cidrs4.len() + self.cidrs6.len() + 1
    }

    pub fn groups_json(&self) -> String {
        let mut items = Vec::with_capacity(self.group_order.len());
        for g in &self.group_order {
            let count = self.group_counts.get(g).copied().unwrap_or(0);
            let sel = self.group_bindings.get(g).map(String::as_str).unwrap_or("");
            items.push(format!(
                "{{\"name\":\"{}\",\"count\":{},\"selected\":\"{}\"}}",
                esc(g), count, esc(sel)
            ));
        }
        format!(
            "{{\"ok\":true,\"total_rules\":{},\"main_group\":\"{}\",\"groups\":[{}]}}",
            self.total_rules(),
            esc(DEFAULT_MAIN_GROUP),
            items.join(",")
        )
    }
}

fn load_cn_ipv4_ranges() -> Vec<(u32, u32)> {
    let mut ranges = Vec::with_capacity(8000);
    for raw in CN_IPV4_TXT.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((net, mask)) = parse_cidr4(line) {
            let end = net | !mask;
            ranges.push((net, end));
        }
    }
    ranges.sort_unstable();
    // Ensure strictly disjoint merged intervals for binary search
    let mut merged: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
    for (s, e) in ranges {
        if let Some(last) = merged.last_mut() {
            if s <= last.1.saturating_add(1) {
                if e > last.1 {
                    last.1 = e;
                }
                continue;
            }
        }
        merged.push((s, e));
    }
    merged
}

fn parse_cidr4(s: &str) -> Option<(u32, u32)> {
    let (ip_s, len_s) = s.split_once('/')?;
    let ip: Ipv4Addr = ip_s.parse().ok()?;
    let bits: u32 = len_s.parse().ok()?;
    if bits > 32 { return None; }
    let mask = if bits == 0 { 0 } else { !0u32 << (32 - bits) };
    Some((u32::from(ip) & mask, mask))
}

fn parse_cidr6(s: &str) -> Option<(u128, u128)> {
    let (ip_s, len_s) = s.split_once('/')?;
    let ip: Ipv6Addr = ip_s.parse().ok()?;
    let bits: u32 = len_s.parse().ok()?;
    if bits > 128 { return None; }
    let mask = if bits == 0 { 0 } else { !0u128 << (128 - bits) };
    Some((u128::from(ip) & mask, mask))
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_minimal_region_default_rules() {
        let eng = RuleEngine::load_default("/tmp/nonexistent-sp-rules", "/tmp/nonexistent-sp-bind");
        assert!(eng.group_order.iter().any(|g| g == "Selected Node"));
        assert!(eng.group_order.iter().any(|g| g == "DIRECT"));
        assert!(eng.group_order.iter().any(|g| g == "Others"));
        assert_eq!(eng.group_order.len(), 3);
        assert_eq!(eng.match_group("192.168.1.1"), "DIRECT");
        assert_eq!(eng.match_group("example.cn"), "DIRECT");
        assert_eq!(eng.match_group("example.com"), "Others");
    }

    #[test]
    fn matches_cn_ipv4_binary_search() {
        let mut eng = RuleEngine::load_default("/tmp/nonexistent-sp-rules-cn", "/tmp/nonexistent-sp-bind-cn");
        assert!(eng.cn_ip_count() > 3000);
        // Well-known domestic Chinese public IPs -> DIRECT
        assert_eq!(eng.match_group("223.5.5.5"), "DIRECT");
        assert_eq!(eng.match_group("114.114.114.114"), "DIRECT");
        assert_eq!(eng.match_group("180.101.50.242"), "DIRECT");
        // Foreign public IPs -> Others (proxied)
        assert_eq!(eng.match_group("1.1.1.1"), "Others");
        assert_eq!(eng.match_group("8.8.8.8"), "Others");
        assert_eq!(eng.match_group("142.250.190.46"), "Others");
        // Explicit user IP-CIDR rule must override built-in CN table
        eng.add_rule_line("IP-CIDR,223.5.5.5/32,Others", false);
        assert_eq!(eng.match_group("223.5.5.5"), "Others");
        // Private LAN stays DIRECT
        assert_eq!(eng.match_group("192.168.1.1"), "DIRECT");
    }

    #[test]
    fn resolves_custom_group_binding_and_rules() {
        let rp = "/tmp/sp-test-rules-v213.txt";
        let bp = "/tmp/sp-test-bind-v213.txt";
        let _ = fs::remove_file(rp);
        let _ = fs::remove_file(bp);
        let mut eng = RuleEngine::load_default(rp, bp);
        eng.ingest_text("rules:\n  - DOMAIN-SUFFIX,mytest.internal,DIRECT\n  - DOMAIN-SUFFIX,video.example,Media\n", true);
        assert_eq!(eng.match_group("sub.mytest.internal"), "DIRECT");
        assert_eq!(eng.match_group("a.video.example"), "Media");
        assert!(eng.rules_for_group("DIRECT").iter().any(|r| r == "DOMAIN-SUFFIX,mytest.internal,DIRECT"));
        assert!(eng.delete_rule_line("DOMAIN-SUFFIX,mytest.internal,DIRECT"));
        assert!(!eng.rules_for_group("DIRECT").iter().any(|r| r == "DOMAIN-SUFFIX,mytest.internal,DIRECT"));
        assert_eq!(eng.resolve_action("DIRECT"), "DIRECT");
        eng.set_binding("Media", "NodeB");
        assert_eq!(eng.resolve_action("Media"), "NodeB");
        let _ = fs::remove_file(rp);
        let _ = fs::remove_file(bp);
    }
}
