use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes},
    StaticSegment,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const CATEGORIES: [&str; 7] = [
    "Morning",
    "Afternoon",
    "Evening",
    "Health",
    "Learning",
    "Productivity",
    "Personal Development",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Habit {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub priority: i16,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MonthData {
    pub habits: Vec<Habit>,
    pub logs: Vec<(i64, u32, String)>, // habit id, day of month, "done" | "na"
    pub goal: i32,
    pub today: String, // YYYY-MM-DD in the user's timezone offset
}

// ---------- server functions ----------
#[server]
pub async fn get_month(year: i32, month: u32) -> Result<MonthData, ServerFnError> {
    use crate::db::{e, pool};
    use sqlx::Row;
    let p = pool();
    let first =
        NaiveDate::from_ymd_opt(year, month, 1).ok_or_else(|| ServerFnError::new("bad month"))?;
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .unwrap();
    let habits = sqlx::query(
        "SELECT h.id, h.name, c.name AS cat, h.priority FROM habits h JOIN categories c ON c.id = h.category_id
         WHERE h.user_id = 1 AND h.active AND h.start_date < $2 AND (h.end_date IS NULL OR h.end_date >= $1)
         ORDER BY h.sort_order, h.id")
        .bind(first).bind(next).fetch_all(p).await.map_err(e)?
        .into_iter().map(|r| Habit { id: r.get("id"), name: r.get("name"), category: r.get("cat"), priority: r.get("priority") }).collect();
    let logs = sqlx::query(
        "SELECT habit_id, EXTRACT(DAY FROM log_date)::int AS d, status FROM habit_logs WHERE log_date >= $1 AND log_date < $2")
        .bind(first).bind(next).fetch_all(p).await.map_err(e)?
        .into_iter().map(|r| (r.get::<i64, _>("habit_id"), r.get::<i32, _>("d") as u32, r.get::<String, _>("status"))).collect();
    let s = sqlx::query("SELECT monthly_goal, tz_offset_min FROM user_settings WHERE user_id = 1")
        .fetch_one(p)
        .await
        .map_err(e)?;
    let off: i32 = s.get("tz_offset_min");
    let today = (chrono::Utc::now() + chrono::Duration::minutes(off as i64))
        .date_naive()
        .to_string();
    Ok(MonthData {
        habits,
        logs,
        goal: s.get("monthly_goal"),
        today,
    })
}

/// Cycles: not done -> done -> not applicable -> not done.
#[server]
pub async fn toggle_log(habit_id: i64, date: String) -> Result<(), ServerFnError> {
    use crate::db::{e, pool};
    let p = pool();
    let d: NaiveDate = date.parse().map_err(e)?;
    let cur: Option<String> =
        sqlx::query_scalar("SELECT status FROM habit_logs WHERE habit_id=$1 AND log_date=$2")
            .bind(habit_id)
            .bind(d)
            .fetch_optional(p)
            .await
            .map_err(e)?;
    match cur.as_deref() {
        None => sqlx::query("INSERT INTO habit_logs(habit_id, log_date, status) VALUES ($1,$2,'done') ON CONFLICT (habit_id, log_date) DO NOTHING"),
        Some("done") => sqlx::query("UPDATE habit_logs SET status='na', updated_at=now() WHERE habit_id=$1 AND log_date=$2"),
        _ => sqlx::query("DELETE FROM habit_logs WHERE habit_id=$1 AND log_date=$2"),
    }.bind(habit_id).bind(d).execute(p).await.map_err(e)?;
    Ok(())
}

#[server]
pub async fn add_habit(name: String, category: String, priority: i16) -> Result<(), ServerFnError> {
    use crate::db::{e, pool};
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ServerFnError::new("Name must be 1-60 characters"));
    }
    if !(1..=3).contains(&priority) {
        return Err(ServerFnError::new("Invalid priority"));
    }
    let r = sqlx::query(
        "INSERT INTO habits(user_id, name, category_id, priority, start_date, sort_order)
         SELECT 1, $1, c.id, $3, date_trunc('month', now())::date, COALESCE((SELECT MAX(sort_order)+1 FROM habits WHERE user_id=1), 0)
         FROM categories c WHERE c.name = $2")
        .bind(name).bind(category).bind(priority).execute(pool()).await.map_err(e)?;
    if r.rows_affected() == 0 {
        return Err(ServerFnError::new("Unknown category"));
    }
    Ok(())
}

#[server]
pub async fn delete_habit(id: i64) -> Result<(), ServerFnError> {
    use crate::db::{e, pool};
    sqlx::query("DELETE FROM habits WHERE id=$1 AND user_id=1")
        .bind(id)
        .execute(pool())
        .await
        .map_err(e)?;
    Ok(())
}

/// (number of habits, completed-count per month Jan..Dec)
#[server]
pub async fn year_summary(year: i32) -> Result<(i64, Vec<i64>), ServerFnError> {
    use crate::db::{e, pool};
    use sqlx::Row;
    let p = pool();
    let from = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
    let to = NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM habits WHERE user_id=1 AND active")
        .fetch_one(p)
        .await
        .map_err(e)?;
    let mut out = vec![0i64; 12];
    for r in sqlx::query(
        "SELECT EXTRACT(MONTH FROM log_date)::int AS m, COUNT(*)::bigint AS c FROM habit_logs
                          WHERE status='done' AND log_date >= $1 AND log_date < $2 GROUP BY 1",
    )
    .bind(from)
    .bind(to)
    .fetch_all(p)
    .await
    .map_err(e)?
    {
        out[(r.get::<i32, _>("m") - 1) as usize] = r.get("c");
    }
    Ok((n, out))
}

// ---------- calculations ----------
fn dim(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (NaiveDate::from_ymd_opt(ny, nm, 1).unwrap() - NaiveDate::from_ymd_opt(y, m, 1).unwrap())
        .num_days() as u32
}
fn pct(done: u32, app: u32) -> f64 {
    if app == 0 {
        0.0
    } else {
        done as f64 * 100.0 / app as f64
    }
}
fn parse_today(s: &str) -> NaiveDate {
    s.parse()
        .unwrap_or_else(|_| NaiveDate::from_ymd_opt(2000, 1, 1).unwrap())
}

struct Stats {
    per: Vec<(u32, u32)>,
    daily: Vec<f64>,
    done: u32,
    app: u32,
    elapsed: u32,
    dim: u32,
}

fn calc(d: &MonthData, y: i32, m: u32) -> Stats {
    let n = dim(y, m);
    let t = parse_today(&d.today);
    let elapsed = if (y, m) < (t.year(), t.month()) {
        n
    } else if (y, m) == (t.year(), t.month()) {
        t.day()
    } else {
        0
    };
    let map: HashMap<(i64, u32), &str> = d
        .logs
        .iter()
        .map(|(h, dd, s)| ((*h, *dd), s.as_str()))
        .collect();
    let mut per = vec![(0u32, 0u32); d.habits.len()];
    let mut daily = vec![];
    for day in 1..=elapsed {
        let (mut a, mut dn) = (0, 0);
        for (i, h) in d.habits.iter().enumerate() {
            match map.get(&(h.id, day)).copied() {
                Some("na") => {}
                Some(_) => {
                    a += 1;
                    dn += 1;
                    per[i].0 += 1;
                    per[i].1 += 1;
                }
                None => {
                    a += 1;
                    per[i].1 += 1;
                }
            }
        }
        daily.push(pct(dn, a));
    }
    let done = per.iter().map(|p| p.0).sum();
    let app = per.iter().map(|p| p.1).sum();
    Stats {
        per,
        daily,
        done,
        app,
        elapsed,
        dim: n,
    }
}

// ---------- components ----------
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body><App/></body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    view! {
        <Stylesheet id="leptos" href="/pkg/habit-tracker.css"/>
        <Title text="Daily Habit Tracker"/>
        <Router><main><Routes fallback=|| "Not found"><Route path=StaticSegment("") view=Home/></Routes></main></Router>
    }
}

#[component]
fn Home() -> impl IntoView {
    let now = chrono::Utc::now().date_naive();
    let ym = RwSignal::new((now.year(), now.month()));
    let sel = RwSignal::new(now.day());
    let ver = RwSignal::new(0u32);
    let data = Resource::new(move || (ym.get(), ver.get()), |((y, m), _)| get_month(y, m));
    // Resource is only read inside an Effect / Transition, then mirrored into a plain signal.
    let today = RwSignal::new(None::<NaiveDate>);
    Effect::new(move |_| {
        if let Some(Ok(d)) = data.get() {
            today.set(Some(parse_today(&d.today)));
        }
    });
    let toggle = Callback::new(move |(h, day): (i64, u32)| {
        let (y, m) = ym.get_untracked();
        spawn_local(async move {
            let _ = toggle_log(h, format!("{y:04}-{m:02}-{day:02}")).await;
            ver.update(|v| *v += 1);
        });
    });
    let shift = move |delta: i32| {
        let (y, m) = ym.get_untracked();
        let idx = y * 12 + (m as i32 - 1) + delta;
        ym.set((idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32));
        sel.set(1);
    };
    let title = move || {
        let (y, m) = ym.get();
        NaiveDate::from_ymd_opt(y, m, 1)
            .unwrap()
            .format("%B %Y")
            .to_string()
    };
    view! {
        <header class="top">
            <div><h1>"Daily Habit Tracker"</h1>
                <p>{title}" · Today: "{move || today.get().map(|t| t.to_string()).unwrap_or_default()}</p></div>
            <nav>
                <button on:click=move |_| shift(-1)>"‹ Prev"</button>
                <button class="primary" on:click=move |_| {
                    let n = chrono::Utc::now().date_naive();
                    let t = today.get_untracked().unwrap_or(n);
                    ym.set((t.year(), t.month())); sel.set(t.day());
                }>"Today"</button>
                <button on:click=move |_| shift(1)>"Next ›"</button>
            </nav>
        </header>
        <Transition fallback=|| view! { <p class="muted">"Loading…"</p> }>
            {move || data.get().map(|r| match r {
                Ok(d) => { let (y, m) = ym.get_untracked(); view! { <Dash d y m sel toggle ver/> }.into_any() }
                Err(e) => view! { <p class="err">"Could not load data: " {e.to_string()}</p> }.into_any(),
            })}
        </Transition>
        <AddHabit ver/>
        <Year ym ver/>
    }
}

#[component]
fn Dash(
    d: MonthData,
    y: i32,
    m: u32,
    sel: RwSignal<u32>,
    toggle: Callback<(i64, u32)>,
    ver: RwSignal<u32>,
) -> impl IntoView {
    let s = calc(&d, y, m);
    let n = s.dim;
    let t = parse_today(&d.today);
    let today_day = if (t.year(), t.month()) == (y, m) {
        Some(t.day())
    } else {
        None
    };
    let month_pct = pct(s.done, s.app);
    let avg = if s.daily.is_empty() {
        0.0
    } else {
        s.daily.iter().sum::<f64>() / s.daily.len() as f64
    };
    let goal = d.goal as f64;
    let today_pct = today_day.and_then(|dd| s.daily.get(dd as usize - 1).copied());
    let map: HashMap<(i64, u32), String> = d
        .logs
        .iter()
        .map(|(h, dd, st)| ((*h, *dd), st.clone()))
        .collect();

    let del = move |id: i64| {
        if window()
            .confirm_with_message("Delete this habit and all its history?")
            .unwrap_or(false)
        {
            spawn_local(async move {
                let _ = delete_habit(id).await;
                ver.update(|v| *v += 1);
            });
        }
    };
    let head = (1..=n)
        .map(|day| view! { <th class=if Some(day) == today_day { "today" } else { "" }>{day}</th> })
        .collect_view();
    let rows = d.habits.iter().enumerate().map(|(i, h)| {
        let (id, name, cat) = (h.id, h.name.clone(), h.category.clone());
        let p = pct(s.per[i].0, s.per[i].1);
        let cells = (1..=n).map(|day| {
            let st = map.get(&(id, day)).map(|x| x.as_str()).unwrap_or("");
            let (k, txt) = match st { "done" => ("done", "✓"), "na" => ("na", "–"), _ => (if day <= s.elapsed { "miss" } else { "future" }, "") };
            let cls = format!("c {k} {}", if Some(day) == today_day { "today" } else { "" });
            view! { <td class=cls on:click=move |_| toggle.run((id, day))>{txt}</td> }
        }).collect_view();
        view! { <tr>
            <td class="name">{name}</td><td class="cat">{cat}</td>{cells}
            <td class="prog"><div class="bar"><i style=format!("width:{p:.0}%")></i></div><b>{format!("{p:.0}%")}</b></td>
            <td><button class="x" title="Delete habit" on:click=move |_| del(id)>"×"</button></td>
        </tr> }
    }).collect_view();

    // line chart (inline SVG)
    let step = if n > 1 { 600.0 / (n - 1) as f64 } else { 600.0 };
    let pts = s
        .daily
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{:.1},{:.1}", i as f64 * step, 150.0 - v * 1.4))
        .collect::<Vec<_>>()
        .join(" ");
    let goal_y = 150.0 - goal * 1.4;

    let habits = d.habits.clone();
    let logs = d.logs.clone();
    let cards = move || {
        let dd = sel.get().clamp(1, n);
        habits.iter().map(|h| {
            let id = h.id;
            let st = logs.iter().find(|l| l.0 == id && l.1 == dd).map(|l| l.2.clone()).unwrap_or_default();
            let (k, txt) = match st.as_str() { "done" => ("done", "✓ Done"), "na" => ("na", "N/A"), _ => ("miss", "Tap to complete") };
            view! { <div class=format!("card {k}") on:click=move |_| toggle.run((id, dd))>
                <div><b>{h.name.clone()}</b><small>{h.category.clone()}</small></div><span>{txt}</span></div> }
        }).collect_view()
    };
    if d.habits.is_empty() {
        return view! { <p class="empty">"No habits yet — add your first habit below."</p> }
            .into_any();
    }
    view! {
        <section class="stats">
            <div class="stat"><small>"Month completion"</small><b>{format!("{month_pct:.0}%")}</b></div>
            <div class="stat"><small>{format!("Goal ({}%)", d.goal)}</small><b>{format!("{:.0}%", (month_pct / goal * 100.0).min(100.0))}</b>
                <div class="bar"><i style=format!("width:{:.0}%", (month_pct / goal * 100.0).min(100.0))></i></div></div>
            <div class="stat"><small>"Avg daily rate"</small><b>{format!("{avg:.0}%")}</b></div>
            <div class="stat"><small>"Habits tracked"</small><b>{d.habits.len()}</b></div>
            <div class="stat"><small>"Completed"</small><b class="g">{s.done}</b></div>
            <div class="stat"><small>"Incomplete"</small><b class="r">{s.app - s.done}</b></div>
            <div class="stat"><small>"Today"</small><b>{today_pct.map(|v| format!("{v:.0}%")).unwrap_or("–".into())}</b></div>
        </section>
        <section class="panel"><h2>"Daily completion"</h2>
            <svg viewBox="-10 -5 620 165" class="chart">
                <line x1="0" x2="600" y1=goal_y y2=goal_y class="goal"/>
                <polyline points=pts fill="none" class="line"/>
            </svg><small class="muted">"Dashed line = monthly goal"</small></section>
        <section class="panel desk"><h2>"Monthly tracker "<small class="muted">"(click: done → N/A → clear)"</small></h2>
            <div class="scroll"><table><thead><tr><th class="name">"Habit"</th><th>"Category"</th>{head}<th>"Progress"</th><th></th></tr></thead>
            <tbody>{rows}</tbody></table></div></section>
        <section class="panel mob"><h2>"Daily view"</h2>
            <div class="daypick">
                <button on:click=move |_| sel.update(|x| if *x > 1 { *x -= 1 })>"‹"</button>
                <span>{move || format!("Day {} of {}", sel.get().clamp(1, n), n)}</span>
                <button on:click=move |_| sel.update(|x| if *x < n { *x += 1 })>"›"</button>
            </div>{cards}</section>
    }.into_any()
}

#[component]
fn AddHabit(ver: RwSignal<u32>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let cat = RwSignal::new("Health".to_string());
    let prio = RwSignal::new(2i16);
    let err = RwSignal::new(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let n = name.get_untracked();
        if n.trim().is_empty() {
            err.set(Some("Please enter a habit name".into()));
            return;
        }
        spawn_local(async move {
            match add_habit(n, cat.get_untracked(), prio.get_untracked()).await {
                Ok(()) => {
                    name.set(String::new());
                    err.set(None);
                    ver.update(|v| *v += 1);
                }
                Err(e) => err.set(Some(e.to_string())),
            }
        });
    };
    view! {
        <section class="panel"><h2>"Add a habit"</h2>
            <form class="add" on:submit=submit>
                <input placeholder="e.g. Meditate" maxlength="60" prop:value=name on:input=move |e| name.set(event_target_value(&e))/>
                <select on:change=move |e| cat.set(event_target_value(&e))>
                    {CATEGORIES.iter().map(|c| view! { <option value=*c selected={*c == "Health"}>{*c}</option> }).collect_view()}
                </select>
                <select on:change=move |e| prio.set(event_target_value(&e).parse().unwrap_or(2))>
                    <option value="1">"High"</option><option value="2" selected>"Medium"</option><option value="3">"Low"</option>
                </select>
                <button class="primary" type="submit">"Add"</button>
            </form>
            {move || err.get().map(|e| view! { <p class="err">{e}</p> })}
        </section>
    }
}

#[component]
fn Year(ym: RwSignal<(i32, u32)>, ver: RwSignal<u32>) -> impl IntoView {
    let res = Resource::new(
        move || (ym.get().0, ver.get()),
        |(y, _)| async move { year_summary(y).await.map(|r| (y, r)) },
    );
    view! {
        <section class="panel"><h2>"Yearly overview"</h2>
            <Transition fallback=|| view! { <p class="muted">"Loading…"</p> }>
                {move || res.get().map(|r| match r {
                    Ok((y, (habits, counts))) => view! {
                        <p class="muted">{format!("Completion by month, {y}")}</p>
                        <div class="year">{counts.iter().enumerate().map(|(i, c)| {
                            let possible = habits * dim(y, i as u32 + 1) as i64;
                            let p = if possible == 0 { 0.0 } else { (*c as f64 * 100.0 / possible as f64).min(100.0) };
                            view! { <div class="ycol"><div class="ybar"><i style=format!("height:{p:.0}%")></i></div>
                                <small>{["J","F","M","A","M","J","J","A","S","O","N","D"][i]}</small><small>{format!("{p:.0}%")}</small></div> }
                        }).collect_view()}</div> }.into_any(),
                    Err(e) => view! { <p class="err">{e.to_string()}</p> }.into_any(),
                })}
            </Transition></section>
    }
}
