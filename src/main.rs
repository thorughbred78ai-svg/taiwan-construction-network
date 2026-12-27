// Taiwan public-works construction network (CPM) schedule control platform.
//
// Self-built CPM engine (AON) + self-drawn SVG network/Gantt in the embedded
// front end. No external chart library or CDN: works fully offline.
// Design references only (no code copied): GanttProject/OpenProject (GPL-3.0),
// LibrePlan (AGPL), ProjectLibre (CPAL), MPXJ (LGPL); Frappe Gantt /
// jsGanttImproved (MIT) lack a CPM core; DHTMLX Community v10+ (MIT) keeps the
// critical path in PRO. Hence the CPM core and the MS Project XML (MSPDI)
// subset import/export are implemented here from scratch.
//
// Built-in example library (6 examples: wastewater treatment plant, building,
// bridge, river revetment, sewer network, road): synthetic networks
// constructed from public structure (see README "example sources"). They are
// NOT official agency network diagrams.

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use axum::{
    extract::{DefaultBodyLimit, Query},
    http::StatusCode,
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::SocketAddr;

const INDEX: &str = include_str!("index.html");
const MAX_BODY: usize = 2 * 1024 * 1024;
const MAX_TASKS: usize = 500;

// ---------------- data model ----------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pred {
    pub code: String,
    #[serde(rename = "type")]
    pub rel: String, // FS | SS | FF | SF
    #[serde(default)]
    pub lag: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub code: String,
    #[serde(default)]
    pub wbs: String,
    pub name: String,
    #[serde(default)]
    pub name_en: String,
    pub duration: i64,
    #[serde(default)]
    pub milestone: bool,
    #[serde(default)]
    pub weight: f64,
    #[serde(default)]
    pub preds: Vec<Pred>,
    #[serde(default)]
    pub actual_start: Option<String>,
    #[serde(default)]
    pub actual_finish: Option<String>,
    #[serde(default)]
    pub percent: f64,
    #[serde(default)]
    pub remaining: Option<i64>,
    #[serde(default)]
    pub delay_reason: String,
    #[serde(default)]
    pub delay_reason_en: String,
    #[serde(default)]
    pub responsible: String,
    #[serde(default)]
    pub extension_days: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaselineEntry {
    pub es: i64,
    pub ef: i64,
    pub duration: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Baseline {
    pub rev: String,
    #[serde(default)]
    pub taken_at: String,
    #[serde(default)]
    pub entries: BTreeMap<String, BaselineEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default = "default_start")]
    pub start_date: String,
    #[serde(default)]
    pub data_date: String,
    #[serde(default)]
    pub baseline_rev: String,
    #[serde(default)]
    pub is_synthetic: bool,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub source_en: String,
    #[serde(default)]
    pub source_urls: Vec<String>,
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub baseline: Option<Baseline>,
}
fn default_start() -> String { "2026-01-01".into() }

// ---------------- dates (civil <-> days, Howard Hinnant algorithm) ----------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}
fn parse_date(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.split('-').collect();
    if p.len() != 3 { return None; }
    let (y, m, d): (i64, i64, i64) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    if !(1900..=2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    let days = days_from_civil(y, m, d);
    if civil_from_days(days) != (y, m, d) { return None; }
    Some(days)
}
fn fmt_date(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

// ---------------- validation ----------------

fn validate(p: &Project) -> Result<(), String> {
    if p.name.trim().is_empty() || p.name.len() > 200 { return Err("project name required (<=200 chars)".into()); }
    if parse_date(&p.start_date).is_none() { return Err("start_date must be YYYY-MM-DD".into()); }
    if !p.data_date.is_empty() && parse_date(&p.data_date).is_none() { return Err("data_date must be YYYY-MM-DD".into()); }
    if p.tasks.is_empty() || p.tasks.len() > MAX_TASKS { return Err(format!("tasks must be 1..={MAX_TASKS}")); }
    let mut codes = HashSet::new();
    for t in &p.tasks {
        if t.code.is_empty() || t.code.len() > 32
            || !t.code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(format!("invalid task code: {}", t.code));
        }
        if !codes.insert(t.code.clone()) { return Err(format!("duplicate task code: {}", t.code)); }
        if t.name.trim().is_empty() || t.name.len() > 200 { return Err(format!("task {} name required", t.code)); }
        if !(0..=10000).contains(&t.duration) { return Err(format!("task {} duration out of range", t.code)); }
        if t.milestone && t.duration != 0 { return Err(format!("milestone {} must have duration 0", t.code)); }
        if !t.weight.is_finite() || !(0.0..=100.0).contains(&t.weight) { return Err(format!("task {} weight out of range", t.code)); }
        if !t.percent.is_finite() || !(0.0..=100.0).contains(&t.percent) { return Err(format!("task {} percent out of range", t.code)); }
        if let Some(r) = t.remaining { if !(0..=10000).contains(&r) { return Err(format!("task {} remaining out of range", t.code)); } }
        if !(-3650..=3650).contains(&t.extension_days) { return Err(format!("task {} extension_days out of range", t.code)); }
        for d in [&t.actual_start, &t.actual_finish].into_iter().flatten() {
            if parse_date(d).is_none() { return Err(format!("task {} actual date must be YYYY-MM-DD", t.code)); }
        }
        if t.preds.len() > 50 { return Err(format!("task {} too many predecessors", t.code)); }
    }
    for t in &p.tasks {
        for pr in &t.preds {
            if !codes.contains(&pr.code) { return Err(format!("task {} predecessor {} not found", t.code, pr.code)); }
            if pr.code == t.code { return Err(format!("task {} cannot precede itself", t.code)); }
            if !["FS", "SS", "FF", "SF"].contains(&pr.rel.as_str()) { return Err(format!("task {} bad relation {}", t.code, pr.rel)); }
            if !(-3650..=3650).contains(&pr.lag) { return Err(format!("task {} lag out of range", t.code)); }
        }
    }
    if let Some(b) = &p.baseline {
        if b.entries.len() > MAX_TASKS { return Err("baseline too large".into()); }
    }
    Ok(())
}

// ---------------- CPM engine ----------------

#[derive(Clone, Debug, Serialize)]
pub struct CpmTask {
    pub code: String,
    pub es: i64, pub ef: i64, pub ls: i64, pub lf: i64,
    pub tf: i64, pub ff: i64,
    pub critical: bool,
    pub driving_pred: Option<String>,
    pub es_date: String, pub ef_date: String, pub ls_date: String, pub lf_date: String,
    pub planned_pct: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct CpmResult {
    pub duration: i64,
    pub finish_date: String,
    pub critical_path: Vec<String>,
    pub tasks: Vec<CpmTask>,
}

/// Required successor start given predecessor start/finish.
fn required_start(rel: &str, lag: i64, es_p: i64, dur_p: i64, dur_s: i64) -> i64 {
    match rel {
        "FS" => es_p + dur_p + lag,
        "SS" => es_p + lag,
        "FF" => es_p + dur_p + lag - dur_s,
        "SF" => es_p + lag - dur_s,
        _ => es_p + dur_p + lag,
    }
}

fn find_cycle(tasks: &[Task], remaining: &HashSet<usize>, idx: &HashMap<String, usize>) -> Vec<String> {
    // DFS over predecessor edges restricted to remaining nodes.
    fn dfs(u: usize, tasks: &[Task], remaining: &HashSet<usize>, idx: &HashMap<String, usize>,
           state: &mut HashMap<usize, u8>, stack: &mut Vec<usize>) -> Option<Vec<usize>> {
        state.insert(u, 1);
        stack.push(u);
        for pr in &tasks[u].preds {
            let v = idx[&pr.code];
            if !remaining.contains(&v) { continue; }
            match state.get(&v).copied().unwrap_or(0) {
                1 => {
                    let pos = stack.iter().position(|&x| x == v).unwrap();
                    let mut cyc: Vec<usize> = stack[pos..].to_vec();
                    cyc.push(v);
                    return Some(cyc);
                }
                0 => if let Some(c) = dfs(v, tasks, remaining, idx, state, stack) { return Some(c); },
                _ => {}
            }
        }
        stack.pop();
        state.insert(u, 2);
        None
    }
    let mut state = HashMap::new();
    let mut stack = Vec::new();
    for &u in remaining {
        if state.get(&u).copied().unwrap_or(0) == 0 {
            if let Some(c) = dfs(u, tasks, remaining, idx, &mut state, &mut stack) {
                return c.iter().map(|&i| tasks[i].code.clone()).collect();
            }
        }
    }
    remaining.iter().map(|&i| tasks[i].code.clone()).collect()
}

fn run_cpm(p: &Project, threshold: i64, delays: &HashMap<String, i64>) -> Result<CpmResult, String> {
    validate(p)?;
    let n = p.tasks.len();
    let idx: HashMap<String, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.code.clone(), i)).collect();
    let dur: Vec<i64> = p.tasks.iter().map(|t| {
        let extra = delays.get(&t.code).copied().unwrap_or(0).clamp(-3650, 3650);
        (t.duration + extra).max(0)
    }).collect();
    // successors: (succ, rel, lag)
    let mut succ: Vec<Vec<(usize, String, i64)>> = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for (i, t) in p.tasks.iter().enumerate() {
        indeg[i] = t.preds.len();
        for pr in &t.preds { succ[idx[&pr.code]].push((i, pr.rel.clone(), pr.lag)); }
    }
    // Kahn topological sort (stable by input order)
    let mut queue: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut head = 0;
    while head < queue.len() {
        let u = queue[head]; head += 1;
        order.push(u);
        for (v, _, _) in &succ[u] {
            indeg[*v] -= 1;
            if indeg[*v] == 0 { queue.push(*v); }
        }
    }
    if order.len() < n {
        let done: HashSet<usize> = order.iter().copied().collect();
        let remaining: HashSet<usize> = (0..n).filter(|i| !done.contains(i)).collect();
        let cyc = find_cycle(&p.tasks, &remaining, &idx);
        return Err(format!("cycle detected: {}", cyc.join(" -> ")));
    }
    // forward pass
    let mut es = vec![0i64; n];
    let mut driving: Vec<Option<String>> = vec![None; n];
    for &i in &order {
        let mut best = 0i64;
        let mut drv: Option<String> = None;
        for pr in &p.tasks[i].preds {
            let pi = idx[&pr.code];
            let v = required_start(&pr.rel, pr.lag, es[pi], dur[pi], dur[i]);
            if v > best { best = v; drv = Some(pr.code.clone()); }
        }
        es[i] = best;
        driving[i] = drv;
    }
    let ef: Vec<i64> = (0..n).map(|i| es[i] + dur[i]).collect();
    let proj = ef.iter().copied().max().unwrap_or(0);
    // backward pass: latest finish
    let mut lf = vec![proj; n];
    for &i in order.iter().rev() {
        let mut best = proj;
        for (s, rel, lag) in &succ[i] {
            let ls_s = lf[*s] - dur[*s];
            let v = match rel.as_str() {
                "FS" => ls_s - lag,
                "SS" => ls_s - lag + dur[i],
                "FF" => ls_s + dur[*s] - lag,
                "SF" => ls_s + dur[*s] - lag + dur[i],
                _ => ls_s - lag,
            };
            if v < best { best = v; }
        }
        lf[i] = best;
    }
    let start0 = parse_date(&p.start_date).unwrap_or(0);
    let data_off = if p.data_date.is_empty() { None } else { parse_date(&p.data_date).map(|d| d - start0) };
    let mut out = Vec::with_capacity(n);
    let mut critical_path = Vec::new();
    for i in 0..n {
        let ls = lf[i] - dur[i];
        let tf = ls - es[i];
        // free float: min slack over successor relations
        let mut ff = proj - ef[i];
        for (s, rel, lag) in &succ[i] {
            let v = match rel.as_str() {
                "FS" => es[*s] - ef[i] - lag,
                "SS" => es[*s] - es[i] - lag,
                "FF" => ef[*s] - ef[i] - lag,
                "SF" => ef[*s] - es[i] - lag,
                _ => es[*s] - ef[i] - lag,
            };
            if v < ff { ff = v; }
        }
        let critical = tf <= threshold;
        if critical { critical_path.push(p.tasks[i].code.clone()); }
        let planned_pct = match data_off {
            None => 0.0,
            Some(d) => {
                if dur[i] == 0 { if d >= es[i] { 100.0 } else { 0.0 } }
                else { (((d - es[i]) as f64) / dur[i] as f64).clamp(0.0, 1.0) * 100.0 }
            }
        };
        out.push(CpmTask {
            code: p.tasks[i].code.clone(),
            es: es[i], ef: ef[i], ls, lf: lf[i], tf, ff,
            critical,
            driving_pred: driving[i].clone(),
            es_date: fmt_date(start0 + es[i]),
            ef_date: fmt_date(start0 + ef[i]),
            ls_date: fmt_date(start0 + ls),
            lf_date: fmt_date(start0 + lf[i]),
            planned_pct: (planned_pct * 10.0).round() / 10.0,
        });
    }
    // critical path in ES order
    let es_map: HashMap<&str, i64> = out.iter().map(|t| (t.code.as_str(), t.es)).collect();
    critical_path.sort_by_key(|c| es_map[c.as_str()]);
    Ok(CpmResult { duration: proj, finish_date: fmt_date(start0 + proj), critical_path, tasks: out })
}

// ---------------- built-in synthetic example ----------------

fn ex_task(code: &str, wbs: &str, name: &str, name_en: &str, duration: i64, weight: f64,
           preds: &[(&str, &str, i64)]) -> Task {
    Task {
        code: code.into(), wbs: wbs.into(), name: name.into(), name_en: name_en.into(),
        duration, milestone: duration == 0, weight,
        preds: preds.iter().map(|(c, r, l)| Pred { code: c.to_string(), rel: r.to_string(), lag: *l }).collect(),
        actual_start: None, actual_finish: None, percent: 0.0, remaining: None,
        delay_reason: String::new(), delay_reason_en: String::new(),
        responsible: String::new(), extension_days: 0,
    }
}

fn example_project() -> Project {
    let mut tasks = vec![
        ex_task("A100","1.1","開工里程碑","Commencement milestone",0,0.0,&[]),
        ex_task("A110","1.2","細部設計送審","Detailed design submission & review",150,5.0,&[("A100","FS",0)]),
        ex_task("A120","1.3","地質調查與測量","Geotechnical investigation & survey",60,1.0,&[("A100","SS",15)]),
        ex_task("B100","2.1","整地及假設工程","Site grading & temporary works",90,3.0,&[("A110","FS",-30),("A120","FS",0)]),
        ex_task("B110","2.2","基樁工程","Pile foundation works",120,5.0,&[("B100","FS",0)]),
        ex_task("C100","3.1","進流抽水站池槽","Influent pumping station structure",240,8.0,&[("B110","FS",0)]),
        ex_task("C110","3.2","初沉池池槽","Primary clarifier structure",210,5.0,&[("B100","FS",30)]),
        ex_task("C120","3.3","生物反應池池槽","Biological reactor structure",270,11.0,&[("B110","FS",0)]),
        ex_task("C130","3.4","二沉池池槽","Secondary clarifier structure",210,7.0,&[("B100","FS",60)]),
        ex_task("C140","3.5","消毒池池槽","Disinfection tank structure",150,3.0,&[("B100","FS",90)]),
        ex_task("C150","3.6","污泥處理機房","Sludge treatment building",180,4.0,&[("B100","FS",45)]),
        ex_task("C160","3.7","管理中心","Administration building",240,5.0,&[("B100","FS",0)]),
        ex_task("D100","4.1","防水及試水","Waterproofing & water-tightness test",90,2.0,&[("C120","SS",180),("C120","FF",0),("C100","FF",0),("C130","FF",0)]),
        ex_task("D110","4.2","廠區管線","Yard piping",180,5.0,&[("B100","FS",90),("C160","SS",60)]),
        ex_task("E100","5.1","機械設備採購","Mechanical equipment procurement",300,7.0,&[("A110","FS",120)]),
        ex_task("E110","5.2","電氣設備採購","Electrical equipment procurement",240,3.0,&[("A100","FS",60)]),
        ex_task("E120","5.3","儀控SCADA採購","Instrumentation & SCADA procurement",210,2.0,&[("A100","FS",90)]),
        ex_task("F100","6.1","進流機械安裝","Influent mechanical installation",100,2.0,&[("C100","FS",28),("E100","FS",0),("D100","SS",30)]),
        ex_task("F110","6.2","初沉機械安裝","Primary clarifier mechanical installation",90,1.5,&[("C110","FS",28),("E100","SS",240)]),
        ex_task("F120","6.3","生物反應機械安裝","Bioreactor mechanical installation",120,4.0,&[("D100","FS",0),("E100","FS",0)]),
        ex_task("F130","6.4","二沉機械安裝","Secondary clarifier mechanical installation",90,1.5,&[("C130","FS",28),("E100","SS",270)]),
        ex_task("F140","6.5","污泥機械安裝","Sludge mechanical installation",110,2.0,&[("C150","FS",28),("E100","SS",255)]),
        ex_task("F150","6.6","消毒機械安裝","Disinfection mechanical installation",90,1.0,&[("C140","FS",28),("E100","SS",270)]),
        ex_task("F160","6.7","電氣安裝","Electrical installation",150,3.0,&[("E110","FS",0),("F120","SS",30)]),
        ex_task("F170","6.8","儀控安裝校正","Instrumentation installation & calibration",90,2.0,&[("E120","FS",0),("F160","FF",15),("F120","SS",60)]),
        ex_task("G100","7.1","管閥試驗","Piping & valve testing",60,1.0,&[("F120","FS",0),("D110","FS",0),("F100","FS",0),("F110","FS",0),("F130","FS",0),("F150","FS",0)]),
        ex_task("G110","7.2","單機試運轉","Individual equipment test run",60,1.5,&[("G100","FS",0),("F170","FS",0),("F140","FS",0)]),
        ex_task("G120","7.3","清水聯動試運轉","Clean-water integrated test run",45,1.0,&[("G110","FS",0)]),
        ex_task("G130","7.4","進水培養馴化","Influent seeding & acclimation",90,2.0,&[("G120","FS",0)]),
        ex_task("G140","7.5","性能驗證","Performance verification",60,1.0,&[("G130","FS",0)]),
        ex_task("G150","7.6","缺失改善","Defect rectification",45,0.5,&[("G140","SS",15)]),
        ex_task("H100","8.1","竣工驗收里程碑","Completion & acceptance milestone",0,0.0,&[("G140","FS",0),("G150","FS",0),("C160","FS",0)]),
    ];
    // Illustrative actuals at data date = day 420 (2027-02-25).
    // (code, actual_start_day, actual_finish_day, percent)
    let start0 = parse_date("2026-01-01").unwrap();
    let actuals: &[(&str, i64, Option<i64>, f64)] = &[
        ("A100",0,Some(0),100.0),("A110",0,Some(148),100.0),("A120",15,Some(78),100.0),
        ("B100",120,Some(212),100.0),("B110",212,Some(335),100.0),
        ("C100",335,None,40.0),("C110",240,None,85.0),("C120",335,None,35.0),
        ("C130",270,None,55.0),("C140",300,None,80.0),("C150",255,None,65.0),
        ("C160",210,None,70.0),("D110",300,None,40.0),
        ("E100",270,None,50.0),("E110",60,None,80.0),("E120",90,None,75.0),
    ];
    for (code, s, f, pct) in actuals {
        if let Some(t) = tasks.iter_mut().find(|t| t.code == *code) {
            t.actual_start = Some(fmt_date(start0 + s));
            t.actual_finish = f.map(|d| fmt_date(start0 + d));
            t.percent = *pct;
            t.remaining = Some(((t.duration as f64) * (1.0 - pct / 100.0)).round() as i64);
        }
    }
    if let Some(t) = tasks.iter_mut().find(|t| t.code == "B110") {
        t.delay_reason = "地質條件與鑽探結果差異，基樁長度調整".into();
        t.delay_reason_en = "Ground conditions differed from borehole data; pile lengths adjusted".into();
        t.responsible = "不可抗力".into();
        t.extension_days = 5;
    }
    if let Some(t) = tasks.iter_mut().find(|t| t.code == "C120") {
        t.delay_reason = "連續降雨影響池槽鋼筋綁紮與澆置".into();
        t.delay_reason_en = "Continuous rainfall affected rebar fixing and concrete pours".into();
        t.responsible = "不可抗力".into();
    }
    if let Some(t) = tasks.iter_mut().find(|t| t.code == "E100") {
        t.delay_reason = "主要設備交期延長，催交中".into();
        t.delay_reason_en = "Lead time of major equipment extended; expediting in progress".into();
        t.responsible = "承包商".into();
    }
    let mut p = Project {
        name: "污水處理廠第一期新建工程（示範）".into(),
        name_en: "Wastewater treatment plant Phase 1 (demonstration)".into(),
        start_date: "2026-01-01".into(),
        data_date: "2027-02-25".into(),
        baseline_rev: "Rev.0".into(),
        is_synthetic: true,
        source: "依公開資料建構之示範，非機關正式網圖。骨架參考內政部國土管理署公開之桃園污水下水道 BOT 興建執行計畫書（第一期 50,000 CMD、約 3 年）與公共工程施工綱要規範第 01103 章「進度管理」；工項、工期與邏輯關係為示範建構，未抄錄任何機關核定網圖。".into(),
        source_en: "Demonstration constructed from public information; not an official agency network. Structure references the NLMA-published Taoyuan sewerage BOT construction execution plan (Phase 1, 50,000 CMD, about 3 years) and Chapter 01103 Schedule Management of the public-works construction specification guidelines. Activities, durations and logic are illustrative.".into(),
        source_urls: vec![
            "https://www.nlma.gov.tw/ch/titlelist/latestnews/15984".into(),
            "https://www.nlma.gov.tw/ch/titlelist/embedded/15188".into(),
        ],
        tasks,
        baseline: None,
    };
    if let Ok(r) = run_cpm(&p, 0, &HashMap::new()) {
        let entries = r.tasks.iter().map(|t| {
            let dur = p.tasks.iter().find(|x| x.code == t.code).map(|x| x.duration).unwrap_or(0);
            (t.code.clone(), BaselineEntry { es: t.es, ef: t.ef, duration: dur })
        }).collect();
        p.baseline = Some(Baseline { rev: "Rev.0".into(), taken_at: "2026-01-01".into(), entries });
    }
    p
}


// ---------------- built-in example library (6 examples) ----------------
// Every example is constructed from public structure and labelled
// "demonstration constructed from public information; not an official
// agency network" (is_synthetic=true, with source text and source URLs).

fn make_example(name: &str, name_en: &str, source: &str, source_en: &str,
                source_urls: &[&str], tasks: Vec<Task>, data_off: i64) -> Project {
    let start0 = parse_date("2026-01-01").unwrap();
    let mut p = Project {
        name: name.into(), name_en: name_en.into(),
        start_date: "2026-01-01".into(),
        data_date: fmt_date(start0 + data_off),
        baseline_rev: "Rev.0".into(), is_synthetic: true,
        source: source.into(), source_en: source_en.into(),
        source_urls: source_urls.iter().map(|s| s.to_string()).collect(),
        tasks, baseline: None,
    };
    if let Ok(r) = run_cpm(&p, 0, &HashMap::new()) {
        let entries = r.tasks.iter().map(|t| {
            let dur = p.tasks.iter().find(|x| x.code == t.code).map(|x| x.duration).unwrap_or(0);
            (t.code.clone(), BaselineEntry { es: t.es, ef: t.ef, duration: dur })
        }).collect();
        p.baseline = Some(Baseline { rev: "Rev.0".into(), taken_at: "2026-01-01".into(), entries });
        // Illustrative progress at the data date: finished activities 100%,
        // in-progress activities at 90% of their planned progress.
        for t in p.tasks.iter_mut() {
            if let Some(c) = r.tasks.iter().find(|x| x.code == t.code) {
                if c.ef <= data_off {
                    t.actual_start = Some(fmt_date(start0 + c.es));
                    t.actual_finish = Some(fmt_date(start0 + c.ef));
                    t.percent = 100.0; t.remaining = Some(0);
                } else if c.es < data_off && t.duration > 0 {
                    let planned = (data_off - c.es) as f64 / t.duration as f64;
                    t.actual_start = Some(fmt_date(start0 + c.es));
                    t.percent = (planned * 90.0).round();
                    t.remaining = Some(((t.duration as f64) * (1.0 - t.percent / 100.0)).round() as i64);
                }
            }
        }
    }
    p
}


fn example_building() -> Project {
    make_example(
        "建築物：學生宿舍統包工程（示範）",
        "Building: student dormitory design-build (demonstration)",
        "依公開資料建構之示範，非機關正式網圖。工項結構參考國立臺灣大學學生宿舍統包工程施工說明（假設工程、擋土、地下室開挖、結構體、機電裝修、景觀）；工期與邏輯關係為示範建構，未抄錄任何機關核定網圖。",
        "Demonstration constructed from public information; not an official agency network. Activity structure references the National Taiwan University student dormitory design-build construction description (temporary works, earth retention, basement excavation, structure, MEP and fit-out, landscaping); durations and logic are illustrative.",
        &["https://ga.ntu.edu.tw/main_ch/fileRename/fileRename.aspx?uid=40&fid=8188&kid=2&site_id=5"],
        vec![
            ex_task("A100", "1.1", "開工里程碑", "Commencement milestone", 0, 0.0, &[]),
            ex_task("A110", "1.2", "細部設計及建照申請", "Detailed design and building permit", 150, 5.0, &[("A100", "FS", 0)]),
            ex_task("A120", "1.3", "地質調查與測量", "Geotechnical investigation and survey", 60, 1.0, &[("A100", "SS", 15)]),
            ex_task("B100", "2.1", "假設工程及圍籬", "Temporary works and hoarding", 45, 2.0, &[("A110", "FS", -30), ("A120", "FS", 0)]),
            ex_task("B110", "2.2", "擋土壁工程", "Earth retention wall", 90, 5.0, &[("B100", "FS", 0)]),
            ex_task("B120", "2.3", "基樁工程", "Pile foundation", 75, 4.0, &[("B110", "SS", 45)]),
            ex_task("B130", "2.4", "地下室開挖及支撐", "Basement excavation and strutting", 105, 6.0, &[("B110", "FS", 0), ("B120", "SS", 60)]),
            ex_task("C100", "3.1", "地下結構體", "Basement structure", 150, 10.0, &[("B130", "FS", 0)]),
            ex_task("C110", "3.2", "地上結構體（低樓層）", "Superstructure (lower floors)", 150, 10.0, &[("C100", "SS", 90)]),
            ex_task("C120", "3.3", "地上結構體（高樓層）", "Superstructure (upper floors)", 180, 13.0, &[("C110", "SS", 90)]),
            ex_task("C130", "3.4", "屋頂防水工程", "Roof waterproofing", 45, 2.0, &[("C120", "FS", 28)]),
            ex_task("D100", "4.1", "外牆及帷幕牆", "Exterior wall and curtain wall", 150, 6.0, &[("C110", "FS", 0), ("C120", "FF", 30)]),
            ex_task("D110", "4.2", "室內裝修工程", "Interior fit-out", 180, 9.0, &[("C120", "SS", 60), ("D100", "SS", 60)]),
            ex_task("E100", "5.1", "電梯及機電設備採購", "Lift and MEP equipment procurement", 345, 4.0, &[("A110", "FS", 180)]),
            ex_task("E110", "5.2", "電氣工程", "Electrical works", 180, 4.0, &[("C110", "SS", 60), ("E100", "SS", 180)]),
            ex_task("E120", "5.3", "給排水及消防工程", "Plumbing, drainage and fire services", 165, 4.0, &[("C100", "SS", 60), ("E110", "SS", 30)]),
            ex_task("E130", "5.4", "空調及弱電工程", "HVAC and low-voltage systems", 120, 3.0, &[("E110", "SS", 45), ("D110", "FF", 0)]),
            ex_task("E140", "5.5", "電梯安裝", "Lift installation", 90, 2.0, &[("C120", "FS", 0), ("E100", "FS", 0)]),
            ex_task("F100", "6.1", "景觀及植栽工程", "Landscaping and planting", 90, 3.0, &[("D100", "FS", 0), ("C130", "FS", 0)]),
            ex_task("F110", "6.2", "戶外鋪面及排水", "External paving and drainage", 75, 2.0, &[("F100", "SS", 30)]),
            ex_task("F120", "6.3", "環境及安全監測", "Environmental and safety monitoring", 600, 1.0, &[("A100", "SF", 660)]),
            ex_task("G100", "7.1", "機電測試及調整", "MEP testing and commissioning", 60, 2.0, &[("E110", "FS", 0), ("E120", "FS", 0), ("E130", "FS", 0), ("E140", "FS", 0), ("D110", "FS", 0)]),
            ex_task("G110", "7.2", "消防及使用執照查驗", "Fire inspection and occupancy permit", 45, 1.0, &[("G100", "SS", 30), ("F100", "SS", 45)]),
            ex_task("G120", "7.3", "缺失改善", "Defect rectification", 45, 1.0, &[("G110", "SS", 15)]),
            ex_task("H100", "8.1", "竣工驗收里程碑", "Completion and acceptance milestone", 0, 0.0, &[("G100", "FS", 0), ("G110", "FS", 0), ("G120", "FS", 0), ("F110", "FS", 0), ("C130", "FS", 0)]),
        ],
        380,
    )
}

fn example_bridge() -> Project {
    make_example(
        "橋樑：LNG 接收站棧橋工程（示範）",
        "Bridge: LNG terminal trestle bridge (demonstration)",
        "依公開資料建構之示範，非機關正式網圖。工項結構參考中油第三座 LNG 接收站棧橋工程公開說明（施工便橋、基樁、樁帽圍堰、基礎、墩柱、上部結構、護欄、伸縮縫）；工期與邏輯關係為示範建構，未抄錄任何機關核定網圖。",
        "Demonstration constructed from public information; not an official agency network. Activity structure references the public description of the CPC third LNG terminal trestle bridge works (temporary access bridge, piles, pile-cap cofferdam, foundations, piers, superstructure, parapets, expansion joints); durations and logic are illustrative.",
        &["http://www.twce.org.tw/modules/freecontent/include.php?fname=twce/paper/1475/3-1.htm"],
        vec![
            ex_task("A100", "1.1", "開工里程碑", "Commencement milestone", 0, 0.0, &[]),
            ex_task("A110", "1.2", "細部設計及施工計畫", "Detailed design and construction plan", 120, 4.0, &[("A100", "FS", 0)]),
            ex_task("A120", "1.3", "海域測量及地質調查", "Marine survey and geotechnical investigation", 60, 2.0, &[("A100", "SS", 15)]),
            ex_task("B100", "2.1", "施工便橋", "Temporary access bridge", 120, 6.0, &[("A110", "FS", -30), ("A120", "FS", 0)]),
            ex_task("B110", "2.2", "基樁打設", "Pile driving", 180, 11.0, &[("B100", "SS", 60)]),
            ex_task("B120", "2.3", "樁帽圍堰工程", "Pile-cap cofferdam", 120, 8.0, &[("B110", "SS", 90)]),
            ex_task("C100", "3.1", "基礎工程", "Foundation works", 150, 10.0, &[("B120", "SS", 60), ("B110", "FF", 30)]),
            ex_task("C110", "3.2", "墩柱工程", "Pier columns", 165, 10.0, &[("C100", "SS", 75)]),
            ex_task("C120", "3.3", "帽梁工程", "Pier cap beams", 105, 6.0, &[("C110", "SS", 90)]),
            ex_task("D100", "4.1", "上部結構預鑄", "Superstructure precasting", 240, 10.0, &[("A110", "FS", 240)]),
            ex_task("D110", "4.2", "上部結構吊裝", "Superstructure erection", 150, 10.0, &[("C120", "FS", 28), ("D100", "SS", 180), ("D100", "FF", 120)]),
            ex_task("D120", "4.3", "橋面版工程", "Bridge deck slab", 105, 6.0, &[("D110", "SS", 60)]),
            ex_task("E100", "5.1", "伸縮縫工程", "Expansion joints", 45, 2.0, &[("D120", "FS", 28)]),
            ex_task("E110", "5.2", "護欄工程", "Parapets and railings", 75, 3.0, &[("D120", "SS", 45), ("E100", "FF", 0)]),
            ex_task("E120", "5.3", "防蝕塗裝工程", "Anti-corrosion coating", 90, 3.0, &[("C110", "FS", 0), ("D110", "FF", 15)]),
            ex_task("E130", "5.4", "管線支撐及照明", "Pipe supports and lighting", 90, 3.0, &[("D120", "SS", 30)]),
            ex_task("E140", "5.5", "航道標誌及防撞設施", "Navigation marks and fenders", 60, 2.0, &[("C110", "FS", 30)]),
            ex_task("F100", "6.1", "海域環境監測", "Marine environmental monitoring", 600, 1.0, &[("A100", "SF", 690)]),
            ex_task("F110", "6.2", "施工便橋拆除", "Temporary access bridge removal", 60, 1.0, &[("D110", "FS", 0), ("E110", "SS", 30)]),
            ex_task("G100", "7.1", "載重試驗及檢測", "Load testing and inspection", 45, 1.0, &[("E100", "FS", 0), ("E110", "FS", 0), ("E130", "FS", 0)]),
            ex_task("G110", "7.2", "缺失改善", "Defect rectification", 45, 1.0, &[("G100", "SS", 15)]),
            ex_task("H100", "8.1", "竣工驗收里程碑", "Completion and acceptance milestone", 0, 0.0, &[("G100", "FS", 0), ("G110", "FS", 0), ("E120", "FS", 0), ("E140", "FS", 0), ("F110", "FS", 0)]),
        ],
        360,
    )
}

fn example_river() -> Project {
    make_example(
        "河川護岸：花蓮溪月眉護岸環境改善（示範）",
        "River revetment: Hualien River Yuemei revetment improvement (demonstration)",
        "依公開資料建構之示範，非機關正式網圖。工項結構參考水利署第九河川局花蓮溪月眉護岸（第2段）環境改善工程施工計畫公開資料（土方、混凝土基礎、襯排塊石、拋石、丁壩、混凝土塊、防汛道路、排水）；工期與邏輯關係為示範建構，未抄錄任何機關核定網圖。",
        "Demonstration constructed from public information; not an official agency network. Activity structure references the public construction plan for the WRA Ninth River Management Office Hualien River Yuemei revetment (Section 2) environmental improvement works (earthworks, concrete foundation, pitched stone, riprap, groynes, concrete blocks, flood-access road, drainage); durations and logic are illustrative.",
        &["https://www-ws.wra.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDIxL3JlbGZpbGUvMC8xODgzMi8zOTU5MmYyMC03MzJkLTQ5MDAtYmQxNy0xMzA4NzE0OWI4ODcucGRm&n=Mi005pa95bel6KiI55WrLnBkZg%3d%3d"],
        vec![
            ex_task("A100", "1.1", "開工里程碑", "Commencement milestone", 0, 0.0, &[]),
            ex_task("A110", "1.2", "測量放樣及施工計畫", "Survey setting-out and construction plan", 30, 2.0, &[("A100", "FS", 0)]),
            ex_task("A120", "1.3", "施工便道及假設工程", "Access road and temporary works", 45, 3.0, &[("A110", "SS", 15)]),
            ex_task("B100", "2.1", "土方開挖", "Earth excavation", 90, 11.0, &[("A120", "FS", 0)]),
            ex_task("B110", "2.2", "圍堰及導排水", "Cofferdam and flow diversion", 60, 5.0, &[("B100", "SS", 30)]),
            ex_task("C100", "3.1", "混凝土基礎", "Concrete foundation", 105, 14.0, &[("B100", "SS", 45), ("B110", "SS", 30)]),
            ex_task("C110", "3.2", "襯排塊石", "Pitched stone revetment", 120, 16.0, &[("C100", "SS", 60)]),
            ex_task("C120", "3.3", "拋石工程", "Riprap placement", 90, 10.0, &[("C110", "SS", 60)]),
            ex_task("C130", "3.4", "丁壩工程", "Groyne works", 120, 8.0, &[("C100", "FS", 0)]),
            ex_task("C140", "3.5", "混凝土塊吊放", "Concrete block placement", 75, 7.0, &[("C120", "SS", 45), ("C130", "SS", 45)]),
            ex_task("D100", "4.1", "護岸回填及整坡", "Revetment backfill and slope trimming", 60, 5.0, &[("C110", "FF", 15), ("C140", "SS", 30)]),
            ex_task("D110", "4.2", "排水溝及涵管", "Drainage ditches and culverts", 60, 5.0, &[("D100", "SS", 30)]),
            ex_task("D120", "4.3", "防汛道路", "Flood-access road", 75, 6.0, &[("D100", "FS", 0), ("D110", "SS", 30)]),
            ex_task("E100", "5.1", "植生綠化工程", "Vegetation and greening", 60, 3.0, &[("D120", "SS", 30), ("D100", "FF", 30)]),
            ex_task("E110", "5.2", "汛期防災及水位監測", "Flood-season preparedness and water-level monitoring", 270, 1.0, &[("A100", "SF", 330)]),
            ex_task("E120", "5.3", "圍堰拆除及河道整理", "Cofferdam removal and channel restoration", 30, 2.0, &[("C140", "FS", 0), ("C120", "FS", 0)]),
            ex_task("F100", "6.1", "竣工測量及檢測", "As-built survey and testing", 30, 1.0, &[("D120", "FS", 0), ("E100", "SS", 30), ("E120", "FS", 0)]),
            ex_task("F110", "6.2", "缺失改善", "Defect rectification", 30, 1.0, &[("F100", "SS", 15)]),
            ex_task("H100", "7.1", "竣工驗收里程碑", "Completion and acceptance milestone", 0, 0.0, &[("F100", "FS", 0), ("F110", "FS", 0), ("E100", "FS", 0)]),
        ],
        200,
    )
}

fn example_sewer() -> Project {
    make_example(
        "下水道管網：污水主幹管工程（示範）",
        "Sewer network: trunk sewer works (demonstration)",
        "依公開資料建構之示範，非機關正式網圖。工項結構參考高雄市中林路污水主幹管工程公開資料（潛盾、短管推進、人孔、工作井、截流設施）；工期與邏輯關係為示範建構，未抄錄任何機關核定網圖。",
        "Demonstration constructed from public information; not an official agency network. Activity structure references the public Kaohsiung Zhonglin Road trunk sewer works information (shield tunnelling, short-pipe jacking, manholes, working shafts, interception facilities); durations and logic are illustrative.",
        &["https://wrb.kcg.gov.tw/ConstructionResultsDetail.aspx?Cond=8eec1267-9701-4946-808a-31d0fd43970b"],
        vec![
            ex_task("A100", "1.1", "開工里程碑", "Commencement milestone", 0, 0.0, &[]),
            ex_task("A110", "1.2", "管線調查及試挖", "Utility investigation and trial pits", 60, 3.0, &[("A100", "FS", 0)]),
            ex_task("A120", "1.3", "交通維持及假設工程", "Traffic management and temporary works", 45, 2.0, &[("A110", "SS", 30)]),
            ex_task("B100", "2.1", "工作井擋土開挖", "Working shaft retention and excavation", 120, 10.0, &[("A110", "FS", 0), ("A120", "SS", 15)]),
            ex_task("B110", "2.2", "到達井施作", "Reception shaft construction", 150, 6.0, &[("B100", "SS", 60)]),
            ex_task("B120", "2.3", "管片及管材採購", "Segment and pipe procurement", 240, 4.0, &[("A110", "FS", 60)]),
            ex_task("C100", "3.1", "潛盾機組裝及試運轉", "Shield machine assembly and trial run", 60, 5.0, &[("B100", "FS", 0)]),
            ex_task("C110", "3.2", "潛盾掘進及環片組裝", "Shield tunnelling and segment erection", 270, 22.0, &[("C100", "FS", 0), ("B110", "FF", 0), ("B120", "FF", 135)]),
            ex_task("C120", "3.3", "短管推進工程", "Short-pipe jacking", 240, 14.0, &[("B110", "FS", 0)]),
            ex_task("D100", "4.1", "人孔施作", "Manhole construction", 120, 8.0, &[("C110", "SS", 180), ("C120", "SS", 90)]),
            ex_task("D110", "4.2", "截流設施工程", "Interception facilities", 105, 7.0, &[("D100", "SS", 45)]),
            ex_task("D120", "4.3", "閘門及機電安裝", "Gate and MEP installation", 75, 4.0, &[("D110", "SS", 60)]),
            ex_task("E100", "5.1", "管內清理及接頭處理", "Pipe cleaning and joint treatment", 60, 3.0, &[("C110", "FS", 0), ("C120", "FF", 15)]),
            ex_task("E110", "5.2", "銜接既有管線", "Connection to existing sewers", 45, 3.0, &[("E100", "SS", 30), ("D110", "FS", 0)]),
            ex_task("F100", "6.1", "回填及路面復舊", "Backfill and pavement reinstatement", 90, 3.0, &[("D100", "FS", 0), ("B110", "FS", 60)]),
            ex_task("F110", "6.2", "交通維持及環境監測", "Traffic management and environmental monitoring", 480, 1.0, &[("A100", "SF", 540)]),
            ex_task("F120", "6.3", "工作井回填復舊", "Working shaft backfill and reinstatement", 60, 2.0, &[("D100", "FS", 0)]),
            ex_task("G100", "7.1", "CCTV 檢視及水密試驗", "CCTV inspection and watertightness test", 45, 2.0, &[("E110", "FS", 0), ("E100", "FS", 0), ("D120", "FS", 0)]),
            ex_task("G110", "7.2", "缺失改善", "Defect rectification", 45, 1.0, &[("G100", "SS", 15), ("F100", "SS", 45)]),
            ex_task("H100", "8.1", "竣工驗收里程碑", "Completion and acceptance milestone", 0, 0.0, &[("G100", "FS", 0), ("G110", "FS", 0), ("F100", "FS", 0), ("F120", "FS", 0)]),
        ],
        270,
    )
}

fn example_road() -> Project {
    make_example(
        "道路：新闢道路工程（示範）",
        "Road: new road construction (demonstration)",
        "依公開資料建構之示範，非機關正式網圖。工項結構參考公路局國道10號里港交流道至新威大橋新闢道路工程公開資料（清除掘除、路堤填築、排水、級配底層、瀝青鋪面、護欄、照明、號誌、景觀）；工期與邏輯關係為示範建構，未抄錄任何機關核定網圖。",
        "Demonstration constructed from public information; not an official agency network. Activity structure references the public Highway Bureau new road works from the National Freeway No. 10 Ligang Interchange to Xinwei Bridge (clearing and grubbing, embankment fill, drainage, graded base, asphalt paving, guardrails, lighting, signals, landscaping); durations and logic are illustrative.",
        &["https://ws.thb.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDY4L3JlbGZpbGUvMTI3NTEvNDExMi8yNWI2YTM5ZC0xMjc2LTQyNzMtYjFkOS01NWVkNTE0YWNlMmMucGRm&n=5Y%2BwMjfnlLLnt5rlu7bkvLjkuIDmqJnmlrDlu7rlt6XnqIsxMTXlubQ25pyI5qqi5qC45pyI5aCxLnBkZg%3D%3D"],
        vec![
            ex_task("A100", "1.1", "開工里程碑", "Commencement milestone", 0, 0.0, &[]),
            ex_task("A110", "1.2", "測量放樣及施工計畫", "Survey setting-out and construction plan", 45, 2.0, &[("A100", "FS", 0)]),
            ex_task("A120", "1.3", "清除及掘除", "Clearing and grubbing", 60, 3.0, &[("A110", "SS", 15)]),
            ex_task("B100", "2.1", "軟弱地盤改良", "Soft ground improvement", 120, 8.0, &[("A120", "SS", 30)]),
            ex_task("B110", "2.2", "路堤填築及壓實", "Embankment fill and compaction", 210, 17.0, &[("B100", "SS", 60), ("A120", "FS", 0)]),
            ex_task("B120", "2.3", "擋土牆工程", "Retaining walls", 150, 6.0, &[("B110", "SS", 90)]),
            ex_task("B130", "2.4", "邊坡防護工程", "Slope protection works", 120, 3.0, &[("B120", "SS", 60)]),
            ex_task("C100", "3.1", "排水箱涵及邊溝", "Drainage box culverts and side ditches", 180, 11.0, &[("B110", "SS", 60)]),
            ex_task("C110", "3.2", "匝道及交叉路口路基", "Ramp and junction subgrade", 150, 8.0, &[("B110", "SS", 120)]),
            ex_task("D100", "4.1", "級配底層", "Graded aggregate base", 105, 8.0, &[("B110", "FS", 28), ("C100", "FF", 15)]),
            ex_task("D110", "4.2", "瀝青鋪面（基層）", "Asphalt paving (binder course)", 75, 6.0, &[("D100", "SS", 45)]),
            ex_task("D120", "4.3", "瀝青鋪面（面層）", "Asphalt paving (surface course)", 60, 7.0, &[("D110", "FS", 0), ("C110", "FS", 28)]),
            ex_task("E100", "5.1", "護欄工程", "Guardrails", 75, 4.0, &[("D110", "SS", 30), ("D120", "FF", 15)]),
            ex_task("E110", "5.2", "標線及標誌", "Road markings and signs", 45, 2.0, &[("D120", "SS", 30)]),
            ex_task("E120", "5.3", "照明工程", "Road lighting", 90, 4.0, &[("C100", "FS", 0), ("D100", "SS", 30)]),
            ex_task("E130", "5.4", "號誌工程", "Traffic signals", 75, 3.0, &[("E120", "SS", 45), ("D120", "FF", 0)]),
            ex_task("F100", "6.1", "景觀植栽工程", "Landscaping and planting", 90, 4.0, &[("B120", "FS", 0), ("B130", "FS", 0), ("D120", "SS", 15)]),
            ex_task("F110", "6.2", "環境及交通監測", "Environmental and traffic monitoring", 540, 1.0, &[("A100", "SF", 570)]),
            ex_task("G100", "7.1", "通車前查驗及試驗", "Pre-opening inspection and testing", 45, 2.0, &[("D120", "FS", 0), ("E100", "FS", 0), ("E110", "FS", 0), ("E130", "FS", 0)]),
            ex_task("G110", "7.2", "缺失改善", "Defect rectification", 45, 1.0, &[("G100", "SS", 15), ("F100", "SS", 45)]),
            ex_task("H100", "8.1", "竣工驗收里程碑", "Completion and acceptance milestone", 0, 0.0, &[("G100", "FS", 0), ("G110", "FS", 0), ("F100", "FS", 0)]),
        ],
        240,
    )
}

pub fn example_ids() -> [&'static str; 6] {
    ["wastewater", "building", "bridge", "river", "sewer", "road"]
}

fn example_by_id(id: &str) -> Option<Project> {
    match id {
        "" | "wastewater" => Some(example_project()),
        "building" => Some(example_building()),
        "bridge" => Some(example_bridge()),
        "river" => Some(example_river()),
        "sewer" => Some(example_sewer()),
        "road" => Some(example_road()),
        _ => None,
    }
}

// ---------------- CSV ----------------

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = text.chars().peekable();
    let mut in_q = false;
    while let Some(c) = chars.next() {
        if in_q {
            if c == '"' {
                if chars.peek() == Some(&'"') { field.push('"'); chars.next(); } else { in_q = false; }
            } else { field.push(c); }
        } else {
            match c {
                '"' if field.is_empty() => in_q = true,
                ',' => { row.push(std::mem::take(&mut field)); }
                '\n' => { row.push(std::mem::take(&mut field)); rows.push(std::mem::take(&mut row)); }
                '\r' => {}
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() { row.push(field); rows.push(row); }
    rows.into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty())).collect()
}
fn preds_to_text(preds: &[Pred]) -> String {
    preds.iter().map(|p| {
        if p.lag == 0 { format!("{}:{}", p.code, p.rel) }
        else { format!("{}:{}{:+}", p.code, p.rel, p.lag) }
    }).collect::<Vec<_>>().join(";")
}
fn parse_preds_text(s: &str) -> Result<Vec<Pred>, String> {
    let mut out = Vec::new();
    for part in s.split([';', ',']).map(|x| x.trim()).filter(|x| !x.is_empty()) {
        let (code, rest) = part.split_once(':').ok_or_else(|| format!("bad predecessor: {part}"))?;
        if rest.len() < 2 { return Err(format!("bad predecessor: {part}")); }
        let rel = &rest[..2];
        let lag_s = &rest[2..];
        let lag: i64 = if lag_s.is_empty() { 0 } else { lag_s.parse().map_err(|_| format!("bad lag: {part}"))? };
        out.push(Pred { code: code.trim().into(), rel: rel.to_uppercase(), lag });
    }
    Ok(out)
}

const CSV_HEADER: &str = "code,wbs,name,name_en,duration,milestone,weight,preds,actual_start,actual_finish,percent,remaining,delay_reason,delay_reason_en,responsible,extension_days";

fn export_csv(p: &Project) -> String {
    let mut s = String::from(CSV_HEADER);
    s.push('\n');
    for t in &p.tasks {
        let cells = [
            t.code.clone(), t.wbs.clone(), t.name.clone(), t.name_en.clone(),
            t.duration.to_string(), if t.milestone { "1".into() } else { "0".into() },
            t.weight.to_string(), preds_to_text(&t.preds),
            t.actual_start.clone().unwrap_or_default(), t.actual_finish.clone().unwrap_or_default(),
            t.percent.to_string(), t.remaining.map(|r| r.to_string()).unwrap_or_default(),
            t.delay_reason.clone(), t.delay_reason_en.clone(), t.responsible.clone(),
            t.extension_days.to_string(),
        ];
        s.push_str(&cells.iter().map(|c| csv_escape(c)).collect::<Vec<_>>().join(","));
        s.push('\n');
    }
    s
}

fn import_csv(text: &str) -> Result<(Project, Vec<String>), String> {
    let rows = parse_csv(text);
    if rows.len() < 2 { return Err("CSV needs a header row and at least one task".into()); }
    let header: Vec<String> = rows[0].iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |name: &str| header.iter().position(|h| h == name);
    let mut warnings = Vec::new();
    for h in &header {
        if !CSV_HEADER.split(',').any(|c| c == h) { warnings.push(format!("ignored unknown column: {h}")); }
    }
    let get = |row: &[String], name: &str| col(name).and_then(|i| row.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut tasks = Vec::new();
    for row in &rows[1..] {
        let duration: i64 = get(row, "duration").parse().map_err(|_| "bad duration in CSV".to_string())?;
        let milestone = matches!(get(row, "milestone").as_str(), "1" | "true" | "TRUE" | "yes") || duration == 0;
        tasks.push(Task {
            code: get(row, "code"), wbs: get(row, "wbs"),
            name: get(row, "name"), name_en: get(row, "name_en"),
            duration: if milestone { 0 } else { duration }, milestone,
            weight: get(row, "weight").parse().unwrap_or(0.0),
            preds: parse_preds_text(&get(row, "preds"))?,
            actual_start: { let v = get(row, "actual_start"); if v.is_empty() { None } else { Some(v) } },
            actual_finish: { let v = get(row, "actual_finish"); if v.is_empty() { None } else { Some(v) } },
            percent: get(row, "percent").parse().unwrap_or(0.0),
            remaining: get(row, "remaining").parse().ok(),
            delay_reason: get(row, "delay_reason"), delay_reason_en: get(row, "delay_reason_en"),
            responsible: get(row, "responsible"),
            extension_days: get(row, "extension_days").parse().unwrap_or(0),
        });
    }
    let p = Project {
        name: "Imported CSV project".into(), name_en: "Imported CSV project".into(),
        start_date: default_start(), data_date: String::new(), baseline_rev: String::new(),
        is_synthetic: false, source: String::new(), source_en: String::new(), source_urls: vec![],
        tasks, baseline: None,
    };
    validate(&p)?;
    Ok((p, warnings))
}

// ---------------- MS Project XML (MSPDI) subset ----------------

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
        .replace("&apos;", "'").replace("&amp;", "&")
}
fn tag_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let a = block.find(&open)? + open.len();
    let b = block[a..].find(&close)? + a;
    Some(xml_unescape(block[a..b].trim()))
}
fn rel_to_mspdi(rel: &str) -> i64 { match rel { "FF" => 0, "FS" => 1, "SF" => 2, "SS" => 3, _ => 1 } }
fn mspdi_to_rel(v: i64) -> &'static str { match v { 0 => "FF", 2 => "SF", 3 => "SS", _ => "FS" } }

fn export_mspdi(p: &Project) -> String {
    let uid: HashMap<&str, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.code.as_str(), i + 1)).collect();
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    s.push_str("<Project xmlns=\"http://schemas.microsoft.com/project\">\n");
    s.push_str(&format!("  <Name>{}</Name>\n", xml_escape(&p.name)));
    s.push_str(&format!("  <StartDate>{}T08:00:00</StartDate>\n", p.start_date));
    s.push_str("  <CalendarUID>1</CalendarUID>\n  <Tasks>\n");
    for (i, t) in p.tasks.iter().enumerate() {
        s.push_str("    <Task>\n");
        s.push_str(&format!("      <UID>{}</UID>\n      <ID>{}</ID>\n", i + 1, i + 1));
        s.push_str(&format!("      <Name>{}</Name>\n", xml_escape(&t.name)));
        s.push_str(&format!("      <WBS>{}</WBS>\n", xml_escape(if t.wbs.is_empty() { &t.code } else { &t.wbs })));
        // 8 working hours per day in the MSPDI subset
        s.push_str(&format!("      <Duration>PT{}H0M0S</Duration>\n", t.duration * 8));
        s.push_str(&format!("      <Milestone>{}</Milestone>\n", if t.milestone { 1 } else { 0 }));
        s.push_str(&format!("      <PercentComplete>{}</PercentComplete>\n", t.percent.round() as i64));
        if let Some(d) = &t.actual_start { s.push_str(&format!("      <ActualStart>{d}T08:00:00</ActualStart>\n")); }
        if let Some(d) = &t.actual_finish { s.push_str(&format!("      <ActualFinish>{d}T17:00:00</ActualFinish>\n")); }
        for pr in &t.preds {
            s.push_str("      <PredecessorLink>\n");
            s.push_str(&format!("        <PredecessorUID>{}</PredecessorUID>\n", uid[pr.code.as_str()]));
            s.push_str(&format!("        <Type>{}</Type>\n", rel_to_mspdi(&pr.rel)));
            // LinkLag unit: tenths of a minute; 1 day = 8h = 4800
            s.push_str(&format!("        <LinkLag>{}</LinkLag>\n", pr.lag * 4800));
            s.push_str("        <LagFormat>7</LagFormat>\n      </PredecessorLink>\n");
        }
        s.push_str("    </Task>\n");
    }
    s.push_str("  </Tasks>\n</Project>\n");
    s
}

fn parse_mspdi_duration(s: &str) -> Option<i64> {
    // PT<h>H<m>M<s>S or P<d>D...
    let s = s.trim();
    if let Some(rest) = s.strip_prefix("PT") {
        let mut hours = 0f64;
        let mut num = String::new();
        for c in rest.chars() {
            if c.is_ascii_digit() || c == '.' { num.push(c); continue; }
            let v: f64 = num.parse().unwrap_or(0.0);
            num.clear();
            match c { 'H' => hours += v, 'M' => hours += v / 60.0, 'S' => hours += v / 3600.0, _ => {} }
        }
        Some((hours / 8.0).round() as i64)
    } else if let Some(rest) = s.strip_prefix('P') {
        let d: f64 = rest.trim_end_matches('D').parse().ok()?;
        Some(d.round() as i64)
    } else { None }
}

fn import_mspdi(text: &str) -> Result<(Project, Vec<String>), String> {
    let mut warnings = Vec::new();
    for unsupported in ["<Resources>", "<Assignments>", "<Calendars>", "<ExtendedAttributes>"] {
        if text.contains(unsupported) {
            warnings.push(format!("unsupported MSPDI section ignored: {}", unsupported.trim_matches(['<', '>'])));
        }
    }
    let name = tag_text(text, "Name").unwrap_or_else(|| "Imported MS Project".into());
    let start_date = tag_text(text, "StartDate")
        .and_then(|d| d.get(..10).map(|s| s.to_string()))
        .filter(|d| parse_date(d).is_some())
        .unwrap_or_else(default_start);
    // split Task blocks (skip summary tasks with OutlineLevel children kept simple: keep all)
    let mut blocks: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find("<Task>") {
        let after = &rest[a + 6..];
        match after.find("</Task>") {
            Some(b) => { blocks.push(after[..b].to_string()); rest = &after[b + 7..]; }
            None => break,
        }
    }
    if blocks.is_empty() { return Err("no <Task> elements found in MSPDI".into()); }
    struct Raw { uid: i64, task: Task, links: Vec<(i64, String, i64)> }
    let mut raws: Vec<Raw> = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        let uid: i64 = tag_text(b, "UID").and_then(|v| v.parse().ok()).unwrap_or(i as i64 + 1);
        if uid == 0 { continue; } // project summary task
        let tname = tag_text(b, "Name").unwrap_or_else(|| format!("Task {uid}"));
        let wbs = tag_text(b, "WBS").unwrap_or_default();
        let duration = tag_text(b, "Duration").and_then(|d| parse_mspdi_duration(&d)).unwrap_or(0);
        let milestone = tag_text(b, "Milestone").map(|v| v == "1").unwrap_or(false) || duration == 0;
        if b.contains("<ConstraintType>") && tag_text(b, "ConstraintType").map(|v| v != "0").unwrap_or(false) {
            warnings.push(format!("task {tname}: date constraints are not supported and were ignored"));
        }
        if b.contains("<Deadline>") { warnings.push(format!("task {tname}: deadline ignored")); }
        let mut links = Vec::new();
        let mut lrest = b.as_str();
        while let Some(a) = lrest.find("<PredecessorLink>") {
            let after = &lrest[a + 17..];
            match after.find("</PredecessorLink>") {
                Some(e) => {
                    let lb = &after[..e];
                    if let Some(puid) = tag_text(lb, "PredecessorUID").and_then(|v| v.parse::<i64>().ok()) {
                        let ty: i64 = tag_text(lb, "Type").and_then(|v| v.parse().ok()).unwrap_or(1);
                        let lag10: i64 = tag_text(lb, "LinkLag").and_then(|v| v.parse().ok()).unwrap_or(0);
                        links.push((puid, mspdi_to_rel(ty).to_string(), (lag10 as f64 / 4800.0).round() as i64));
                    }
                    lrest = &after[e + 18..];
                }
                None => break,
            }
        }
        raws.push(Raw {
            uid,
            task: Task {
                code: format!("T{uid}"), wbs, name: tname, name_en: String::new(),
                duration: if milestone { 0 } else { duration }, milestone,
                weight: 0.0, preds: vec![],
                actual_start: tag_text(b, "ActualStart").and_then(|d| d.get(..10).map(|s| s.to_string())).filter(|d| parse_date(d).is_some()),
                actual_finish: tag_text(b, "ActualFinish").and_then(|d| d.get(..10).map(|s| s.to_string())).filter(|d| parse_date(d).is_some()),
                percent: tag_text(b, "PercentComplete").and_then(|v| v.parse().ok()).unwrap_or(0.0),
                remaining: None, delay_reason: String::new(), delay_reason_en: String::new(),
                responsible: String::new(), extension_days: 0,
            },
            links,
        });
    }
    let uid_set: HashSet<i64> = raws.iter().map(|r| r.uid).collect();
    let mut tasks = Vec::new();
    for r in raws {
        let mut t = r.task;
        for (puid, rel, lag) in r.links {
            if uid_set.contains(&puid) {
                t.preds.push(Pred { code: format!("T{puid}"), rel, lag });
            } else {
                warnings.push(format!("task {}: predecessor UID {puid} not found, link dropped", t.code));
            }
        }
        tasks.push(t);
    }
    warnings.push("MSPDI subset: durations converted at 8 working hours/day; weights, delay reasons and baseline are not carried".into());
    let p = Project {
        name: name.clone(), name_en: name, start_date, data_date: String::new(),
        baseline_rev: String::new(), is_synthetic: false,
        source: String::new(), source_en: String::new(), source_urls: vec![],
        tasks, baseline: None,
    };
    validate(&p)?;
    Ok((p, warnings))
}

// ---------------- persistence (fixed filename, atomic write) ----------------

fn data_file() -> std::path::PathBuf {
    let dir = std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into());
    std::path::Path::new(&dir).join("project.json")
}
fn save_project(p: &Project) -> Result<(), String> {
    validate(p)?;
    let text = serde_json::to_string_pretty(p).map_err(|e| e.to_string())?;
    if text.len() > MAX_BODY { return Err("project too large".into()); }
    let path = data_file();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}
fn load_project() -> Option<Project> {
    let path = data_file();
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() as usize > MAX_BODY { return None; }
    let text = std::fs::read_to_string(&path).ok()?;
    let p: Project = serde_json::from_str(&text).ok()?;
    validate(&p).ok()?;
    Some(p)
}

// ---------------- API ----------------

fn err(msg: impl Into<String>) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::BAD_REQUEST, Json(json!({"error": msg.into()})))
}

#[derive(Deserialize)]
struct CpmReq {
    project: Project,
    #[serde(default)]
    threshold: i64,
    #[serde(default)]
    delays: HashMap<String, i64>,
}
async fn api_cpm(Json(req): Json<CpmReq>) -> impl IntoResponse {
    match run_cpm(&req.project, req.threshold.clamp(-3650, 3650), &req.delays) {
        Ok(r) => Json(json!(r)).into_response(),
        Err(m) => err(m).into_response(),
    }
}
#[derive(Deserialize)]
struct ExampleQuery {
    #[serde(default)]
    id: String,
}
async fn api_example(Query(q): Query<ExampleQuery>) -> impl IntoResponse {
    match example_by_id(&q.id) {
        Some(p) => {
            let cpm = run_cpm(&p, 0, &HashMap::new()).ok();
            Json(json!({"project": p, "cpm": cpm})).into_response()
        }
        None => err(format!("unknown example id: {}", q.id)).into_response(),
    }
}
async fn api_examples() -> impl IntoResponse {
    let examples: Vec<serde_json::Value> = example_ids().iter().map(|id| {
        let p = example_by_id(id).unwrap();
        let cpm = run_cpm(&p, 0, &HashMap::new()).ok();
        json!({
            "id": id, "name": p.name, "name_en": p.name_en,
            "is_synthetic": p.is_synthetic, "source_urls": p.source_urls,
            "task_count": p.tasks.len(),
            "relation_count": p.tasks.iter().map(|t| t.preds.len()).sum::<usize>(),
            "duration": cpm.as_ref().map(|c| c.duration),
            "finish_date": cpm.as_ref().map(|c| c.finish_date.clone()),
            "critical_path": cpm.as_ref().map(|c| c.critical_path.clone()).unwrap_or_default(),
        })
    }).collect();
    Json(json!({"examples": examples}))
}
async fn api_get_project() -> impl IntoResponse {
    match load_project() {
        Some(p) => Json(json!({"project": p, "saved": true})),
        None => Json(json!({"project": example_project(), "saved": false})),
    }
}
async fn api_put_project(Json(p): Json<Project>) -> impl IntoResponse {
    match save_project(&p) {
        Ok(()) => Json(json!({"ok": true})).into_response(),
        Err(m) => err(m).into_response(),
    }
}
#[derive(Deserialize)]
struct ImportReq { format: String, content: String }
async fn api_import(Json(req): Json<ImportReq>) -> impl IntoResponse {
    if req.content.len() > MAX_BODY { return err("import content too large").into_response(); }
    let result = match req.format.as_str() {
        "csv" => import_csv(&req.content),
        "xml" | "mspdi" => import_mspdi(&req.content),
        "json" => serde_json::from_str::<Project>(&req.content)
            .map_err(|e| format!("invalid JSON project: {e}"))
            .and_then(|p| { validate(&p)?; Ok((p, Vec::new())) }),
        other => Err(format!("unknown format: {other}")),
    };
    match result {
        Ok((p, warnings)) => {
            let cpm = run_cpm(&p, 0, &HashMap::new());
            match cpm {
                Ok(c) => Json(json!({"project": p, "warnings": warnings, "cpm": c})).into_response(),
                Err(m) => Json(json!({"project": p, "warnings": warnings, "cpm_error": m})).into_response(),
            }
        }
        Err(m) => err(m).into_response(),
    }
}
#[derive(Deserialize)]
struct ExportReq { format: String, project: Project }
async fn api_export(Json(req): Json<ExportReq>) -> impl IntoResponse {
    if let Err(m) = validate(&req.project) { return err(m).into_response(); }
    let (content, filename, warnings): (String, &str, Vec<String>) = match req.format.as_str() {
        "csv" => (export_csv(&req.project), "schedule.csv", vec![]),
        "xml" | "mspdi" => (export_mspdi(&req.project), "schedule.xml",
            vec!["MSPDI subset: weights, delay reasons, responsible party and baseline are not exported".into()]),
        "json" => (serde_json::to_string_pretty(&req.project).unwrap_or_default(), "schedule.json", vec![]),
        other => return err(format!("unknown format: {other}")).into_response(),
    };
    Json(json!({"content": content, "filename": filename, "warnings": warnings})).into_response()
}
async fn health() -> impl IntoResponse {
    Json(json!({"status": "ok", "service": "taiwan-construction-network", "version": env!("CARGO_PKG_VERSION")}))
}

// systemd socket activation + idle auto-exit (no extra dependencies).
static LAST_ACTIVITY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn idle_now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
async fn track_activity(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    next.run(req).await
}
fn spawn_idle_exit() {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    let timeout: u64 = std::env::var("IDLE_TIMEOUT_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(600);
    if timeout == 0 { return; }
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(timeout.min(5).max(1)));
        let last = LAST_ACTIVITY.load(std::sync::atomic::Ordering::Relaxed);
        if idle_now_secs().saturating_sub(last) >= timeout {
            println!("idle timeout ({timeout}s) reached, exiting");
            std::process::exit(0);
        }
    });
}
async fn make_listener(addr: &str) -> std::io::Result<tokio::net::TcpListener> {
    let listen_fds: i32 = std::env::var("LISTEN_FDS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    #[cfg(unix)]
    return if listen_fds >= 1 {
        use std::os::unix::io::FromRawFd;
        let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
        std_listener.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(std_listener)
    } else {
        tokio::net::TcpListener::bind(&addr).await
    };
    #[cfg(not(unix))]
    {
        let _ = listen_fds;
        tokio::net::TcpListener::bind(&addr).await
    }
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/health", get(health))
        .route("/api/example", get(api_example))
        .route("/api/examples", get(api_examples))
        .route("/api/project", get(api_get_project).put(api_put_project))
        .route("/api/cpm", post(api_cpm))
        .route("/api/import", post(api_import))
        .route("/api/export", post(api_export))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(axum::middleware::from_fn(track_activity));
    let port: u16 = std::env::var("PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8910);
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| format!("127.0.0.1:{port}"));
    println!("taiwan-construction-network listening on http://{addr}");
    let listener = match make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    spawn_idle_exit();
    if let Err(e) = axum::serve(listener, app).await { eprintln!("error: server failed: {e}"); std::process::exit(1); }
}

// ---------------- tests ----------------

#[cfg(test)]
mod tests {
    use super::*;

    fn t(code: &str, dur: i64, preds: &[(&str, &str, i64)]) -> Task {
        ex_task(code, "", code, code, dur, 0.0, preds)
    }
    fn proj(tasks: Vec<Task>) -> Project {
        Project { name: "test".into(), name_en: "test".into(), start_date: "2026-01-01".into(),
            data_date: String::new(), baseline_rev: String::new(), is_synthetic: false,
            source: String::new(), source_en: String::new(), source_urls: vec![], tasks, baseline: None }
    }
    fn get<'a>(r: &'a CpmResult, code: &str) -> &'a CpmTask {
        r.tasks.iter().find(|x| x.code == code).unwrap()
    }

    #[test]
    fn cpm_hand_case_all_relations() {
        // Hand calc (see README): A5; B4 FS A; C6 SS+2 A; D3 FS B, FF+0 C;
        // E2 SF+8 A; F0 FS D, FS E.
        // ES/EF: A0/5 B5/9 C2/8 D9/12 E6/8 F12/12, project 12.
        // LS/LF: A0/5 B5/9 C6/12 D9/12 E10/12 F12/12.
        // TF: A0 B0 C4 D0 E4 F0. FF: A0 B0 C4 D0 E4 F0.
        let p = proj(vec![
            t("A", 5, &[]),
            t("B", 4, &[("A", "FS", 0)]),
            t("C", 6, &[("A", "SS", 2)]),
            t("D", 3, &[("B", "FS", 0), ("C", "FF", 0)]),
            t("E", 2, &[("A", "SF", 8)]),
            t("F", 0, &[("D", "FS", 0), ("E", "FS", 0)]),
        ]);
        let r = run_cpm(&p, 0, &HashMap::new()).unwrap();
        assert_eq!(r.duration, 12);
        let want = [("A",0,5,0,5,0,0),("B",5,9,5,9,0,0),("C",2,8,6,12,4,4),
                    ("D",9,12,9,12,0,0),("E",6,8,10,12,4,4),("F",12,12,12,12,0,0)];
        for (c, es, ef, ls, lf, tf, ff) in want {
            let x = get(&r, c);
            assert_eq!((x.es, x.ef, x.ls, x.lf, x.tf, x.ff), (es, ef, ls, lf, tf, ff), "task {c}");
        }
        assert_eq!(r.critical_path, vec!["A", "B", "D", "F"]);
        assert_eq!(get(&r, "D").driving_pred.as_deref(), Some("B"));
        assert_eq!(get(&r, "F").driving_pred.as_deref(), Some("D"));
        // threshold: TF<=4 marks everything critical
        let r2 = run_cpm(&p, 4, &HashMap::new()).unwrap();
        assert_eq!(r2.critical_path.len(), 6);
    }

    #[test]
    fn cpm_lag_and_negative_lag() {
        // A10; B5 FS+28 A (curing) => ES38; C5 FS-3 A => ES7; project 43.
        let p = proj(vec![t("A",10,&[]), t("B",5,&[("A","FS",28)]), t("C",5,&[("A","FS",-3)])]);
        let r = run_cpm(&p, 0, &HashMap::new()).unwrap();
        assert_eq!(get(&r,"B").es, 38);
        assert_eq!(get(&r,"C").es, 7);
        assert_eq!(r.duration, 43);
        assert_eq!(get(&r,"C").tf, 31);
    }

    #[test]
    fn cycle_reports_path() {
        let p = proj(vec![t("A",1,&[("C","FS",0)]), t("B",1,&[("A","FS",0)]), t("C",1,&[("B","FS",0)])]);
        let e = run_cpm(&p, 0, &HashMap::new()).unwrap_err();
        assert!(e.contains("cycle"), "{e}");
        for c in ["A", "B", "C"] { assert!(e.contains(c), "{e}"); }
    }

    #[test]
    fn example_regression() {
        let p = example_project();
        assert!(p.is_synthetic);
        assert_eq!(p.tasks.len(), 32);
        let w: f64 = p.tasks.iter().map(|t| t.weight).sum();
        assert!((w - 100.0).abs() < 1e-9, "weights sum {w}");
        let (mut fs, mut ss, mut ff) = (0, 0, 0);
        for t in &p.tasks { for pr in &t.preds {
            match pr.rel.as_str() { "FS" => fs += 1, "SS" => ss += 1, "FF" => ff += 1, _ => {} }
        }}
        assert_eq!((fs, ss, ff), (40, 11, 4));
        let r = run_cpm(&p, 0, &HashMap::new()).unwrap();
        assert_eq!(r.duration, 1050);
        assert_eq!(r.finish_date, "2028-11-16");
        assert_eq!(r.critical_path,
            vec!["A100","A110","B100","B110","C120","D100","F120","F160","F170","G110","G120","G130","G140","G150","H100"]);
        assert_eq!(get(&r, "E100").tf, 30);   // near-critical procurement
        assert_eq!(get(&r, "C160").tf, 285);  // clear float: admin building
        assert_eq!(get(&r, "G100").tf, 15);
        assert_eq!(get(&r, "D100").driving_pred.as_deref(), Some("C120"));
        assert_eq!(get(&r, "F120").driving_pred.as_deref(), Some("D100"));
        assert_eq!(get(&r, "F170").driving_pred.as_deref(), Some("F160"));
        // delay simulation: +30 on critical C120 pushes finish by 30;
        // +100 on C160 (float 285) does not move finish.
        let mut d = HashMap::new(); d.insert("C120".to_string(), 30);
        assert_eq!(run_cpm(&p, 0, &d).unwrap().duration, 1080);
        let mut d2 = HashMap::new(); d2.insert("C160".to_string(), 100);
        assert_eq!(run_cpm(&p, 0, &d2).unwrap().duration, 1050);
        // baseline snapshot matches CPM
        let b = p.baseline.as_ref().unwrap();
        assert_eq!(b.entries["C120"].es, 330);
        assert_eq!(b.entries["H100"].ef, 1050);
    }


    #[test]
    fn example_library_regression() {
        // (id, tasks, (FS, SS, FF, SF), duration, finish, critical path, source URL prefix)
        let cases: &[(&str, usize, (usize, usize, usize, usize), i64, &str, &[&str], &str)] = &[
            ("wastewater", 32, (40, 11, 4, 0), 1050, "2028-11-16", &["A100", "A110", "B100", "B110", "C120", "D100", "F120", "F160", "F170", "G110", "G120", "G130", "G140", "G150", "H100"], "nlma.gov.tw"),
            ("building", 25, (23, 16, 2, 1), 945, "2028-08-03", &["A100", "A110", "B100", "B110", "B120", "B130", "C100", "C110", "C120", "D100", "D110", "E130", "G100", "G110", "G120", "H100"], "https://ga.ntu.edu.tw/main_ch/fileRename/fileRename.aspx?uid"),
            ("bridge", 22, (17, 12, 4, 1), 896, "2028-06-15", &["A100", "A110", "B100", "B110", "B120", "C100", "C110", "C120", "D110", "D120", "E110", "E100", "G100", "G110", "H100"], "http://www.twce.org.tw/modules/freecontent/include.php?fname"),
            ("river", 19, (11, 14, 2, 1), 495, "2027-05-11", &["A100", "A110", "A120", "B100", "B110", "C100", "C110", "C120", "C140", "D100", "D110", "D120", "F100", "F110", "H100"], "https://www-ws.wra.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvND"),
            ("sewer", 20, (18, 10, 3, 1), 675, "2027-11-07", &["A100", "A110", "B100", "C100", "C110", "D100", "D110", "E110", "G100", "G110", "H100"], "https://wrb.kcg.gov.tw/ConstructionResultsDetail.aspx?Cond=8"),
            ("road", 21, (15, 15, 3, 1), 598, "2027-08-22", &["A100", "A110", "A120", "B100", "B110", "D100", "D110", "D120", "E100", "E110", "G100", "G110", "H100"], "https://ws.thb.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDY4L3"),
        ];
        assert_eq!(example_ids().len(), 6);
        assert!(example_by_id("nope").is_none());
        for (id, n, rel, dur, fin, crit, url_prefix) in cases {
            let p = example_by_id(id).unwrap_or_else(|| panic!("example {id}"));
            assert!(p.is_synthetic, "{id}");
            assert!(p.source.contains("依公開資料建構之示範，非機關正式網圖"), "{id} source label");
            assert!(p.source_en.contains("not an official agency network"), "{id} source_en label");
            assert!(p.source_urls.iter().any(|u| u.contains(url_prefix)), "{id} source url");
            assert_eq!(p.tasks.len(), *n, "{id} task count");
            let w: f64 = p.tasks.iter().map(|t| t.weight).sum();
            assert!((w - 100.0).abs() < 1e-9, "{id} weights sum {w}");
            for t in &p.tasks {
                assert!(!t.name_en.is_empty() && t.name_en.is_ascii(), "{id} {} name_en", t.code);
            }
            let (mut fs, mut ss, mut ff, mut sf) = (0, 0, 0, 0);
            for t in &p.tasks { for pr in &t.preds {
                match pr.rel.as_str() { "FS" => fs += 1, "SS" => ss += 1, "FF" => ff += 1, "SF" => sf += 1, other => panic!("{id} bad rel {other}") }
            }}
            assert_eq!((fs, ss, ff, sf), *rel, "{id} relation counts");
            let r = run_cpm(&p, 0, &HashMap::new()).unwrap();
            assert_eq!(r.duration, *dur, "{id} duration");
            assert_eq!(r.finish_date, *fin, "{id} finish");
            assert_eq!(r.critical_path, *crit, "{id} critical path");
            assert!(p.baseline.is_some(), "{id} baseline");
        }
    }

    #[test]
    fn csv_roundtrip() {
        let p = example_project();
        let csv = export_csv(&p);
        let (q, warnings) = import_csv(&csv).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(q.tasks.len(), 32);
        let r = run_cpm(&q, 0, &HashMap::new()).unwrap();
        assert_eq!(r.duration, 1050);
        assert_eq!(q.tasks.iter().find(|t| t.code == "F100").unwrap().preds.len(), 3);
    }

    #[test]
    fn mspdi_roundtrip() {
        let p = example_project();
        let xml = export_mspdi(&p);
        assert!(xml.contains("<PredecessorLink>"));
        let (q, warnings) = import_mspdi(&xml).unwrap();
        assert!(!warnings.is_empty());
        assert_eq!(q.tasks.len(), 32);
        let r = run_cpm(&q, 0, &HashMap::new()).unwrap();
        assert_eq!(r.duration, 1050);
        // C120 is UID 8, D100 UID 13 with FF link from C120
        let d100 = q.tasks.iter().find(|t| t.code == "T13").unwrap();
        assert!(d100.preds.iter().any(|pr| pr.code == "T8" && pr.rel == "FF"));
    }

    #[test]
    fn validation_rejects_bad_input() {
        let mut p = example_project();
        p.tasks[1].code = "A100".into(); // duplicate
        assert!(validate(&p).is_err());
        let mut p2 = example_project();
        p2.tasks[1].preds[0].code = "ZZZ".into();
        assert!(validate(&p2).is_err());
        let mut p3 = example_project();
        p3.tasks[0].duration = 5; // milestone with duration
        assert!(validate(&p3).is_err());
    }

    #[test]
    fn date_conversion() {
        assert_eq!(fmt_date(parse_date("2026-01-01").unwrap() + 1050), "2028-11-16");
        assert_eq!(fmt_date(parse_date("2026-01-01").unwrap() + 420), "2027-02-25");
        assert!(parse_date("2026-02-30").is_none());
    }
}
