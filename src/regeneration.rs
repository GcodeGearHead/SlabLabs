use super::*;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
thread_local! {static SERIES:std::cell::Cell<usize>=const{std::cell::Cell::new(1)};}
pub(super) fn label(name: String) -> String {
    let n = SERIES.get();
    if n == 1 {
        name
    } else {
        format!("SL{n} {name}")
    }
}
fn digest(v: &Value) -> String {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    format!("{:016x}", h.finish())
}
fn source_key(body: &Value) -> String {
    let mut body = body.clone();
    if let Some(obj) = body.as_object_mut() {
        obj.remove("visible");
    }
    digest(&body)
}
fn settings_key(params: &Value) -> String {
    let mut p = params.clone();
    if let Some(fields) = p.as_object_mut() {
        fields.retain(|k, _| {
            !matches!(
                k.as_str(),
                "body"
                    | "output_action"
                    | "confirm_replace"
                    | "replace_revision"
                    | "review_revision"
                    | "acknowledge_warnings"
                    | "assembly_interlock_status"
                    | "assembly_step"
                    | "split_scope"
                    | "split_advanced"
                    | "split_details"
                    | "spacing_auto_reference_mm"
                    | "set2_spacing_auto_reference_mm"
                    | "slice_mode_state"
                    | "reset_slice_mode"
                    | "file_prefix"
                    | "regeneration"
            ) && !k.starts_with("profile_")
                && !k.starts_with("export_")
                && !profiles::inactive_slice_field(k, params)
        });
    }
    digest(&p)
}
pub(super) fn inspect() -> Result<Value, PluginError> {
    run_json(
        "document.inspect",
        json!({"bodies":true,"measure":true,"timeline":true,"sketch_counts":true}),
    )
}
pub(super) fn dialog_design(p: &Value, old: &Value) -> Result<Value, PluginError> {
    let details = !old.is_null();
    let raw = commands::run(
        "document.inspect",
        &json!({
            "bodies":"names", "timeline":if details {json!("summary")} else {json!(false)},
            "sketch_counts":details
        })
        .to_string(),
    )?;
    let mut design: Value = if raw.len() <= 14_000 {
        serde_json::from_str(&raw).map_err(|e| invalid("body", e))?
    } else {
        let compact = commands::run("document.inspect", r#"{"bodies":"names","timeline":false}"#)?;
        if compact.len() > 25_000 {
            return Err(invalid("body", "Live checks unavailable for this design."));
        }
        let mut d: Value = serde_json::from_str(&compact).map_err(|e| invalid("body", e))?;
        d["deferred"] = json!(true);
        d
    };
    let names = design["bodies"]
        .as_array()
        .ok_or_else(|| invalid("body", "Missing body list."))?;
    let name = p["body"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| old["source"].as_str());
    let mut matches = names
        .iter()
        .enumerate()
        .filter(|(_, b)| name.is_none_or(|n| *b == n));
    let offset = matches.next().map(|(i, _)| i);
    if offset.is_none() || matches.next().is_some() {
        design["bodies"] = json!([]);
        return Ok(design);
    }
    let mut measured = run_json(
        "document.inspect",
        json!({"measure":true,"timeline":false,"offset":offset,"limit":1}),
    )?;
    design["bodies"] = measured["bodies"].take();
    Ok(design)
}
fn tree() -> Result<Value, PluginError> {
    run_json("component.list", json!({"bodies":true,"compact":false}))
}
pub(super) fn previous() -> Result<Value, PluginError> {
    let data = run_json("storage.get", json!({}))?;
    if data["read_only"] == true {
        return Err(invalid(
            "output_action",
            "Newer SlabLabs data. Use a compatible plugin to preserve it.",
        ));
    }
    let doc = &data["document"];
    if !doc.is_null() && doc["schema"] != 1 {
        return Err(invalid(
            "output_action",
            "Unrecognized ownership record. No changes made.",
        ));
    }
    Ok(doc.clone())
}
pub(super) fn source<'a>(
    design: &'a Value,
    p: &Value,
    old: &Value,
) -> Result<&'a Value, PluginError> {
    let name = p["body"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| old["source"].as_str());
    let bodies = design["bodies"]
        .as_array()
        .ok_or_else(|| invalid("body", "Missing body list."))?;
    select_body(bodies, name)
}
fn component<'a>(tree: &'a Value, id: u64) -> Option<&'a Value> {
    tree["components"]
        .as_array()?
        .iter()
        .find(|c| c["id"] == id)
}
// Match component and feature identities, never a display name alone.
fn inventory(ids: &[u64], tree: &Value, design: &Value, source: &str) -> Option<Value> {
    if ids.is_empty() || ids.len() > 2 || ids.contains(&0) || ids.first() == ids.get(1) {
        return None;
    }
    let mut timeline = std::collections::BTreeMap::new();
    for feature in design["timeline"].as_array()? {
        if let Some(name) = feature["name"].as_str() {
            timeline
                .entry(name)
                .and_modify(|id| *id = None)
                .or_insert(feature["id"].as_u64());
        }
    }
    let mut features: Vec<u64> = Vec::new();
    let mut components = Vec::new();
    for &id in ids {
        let c = component(tree, id)?;
        if !c["children"].as_array()?.is_empty()
            || !c["construction"].as_array()?.is_empty()
            || c["occurrences"].as_array()?.len() != 1
            || c["bodies"].as_array()?.iter().any(|b| b == source)
        {
            return None;
        }
        components.push(c);
        for key in ["features", "sketches"] {
            for name in c[key].as_array()? {
                features.push(timeline.get(name.as_str()?).copied().flatten()?);
            }
        }
    }
    if features.is_empty() {
        return None;
    }
    Some(json!({"members":digest(&json!(components)),"features":features}))
}
fn ids(record: &Value) -> Option<Vec<u64>> {
    record["ids"]
        .as_array()?
        .iter()
        .map(Value::as_u64)
        .collect()
}
fn verified(old: &Value, tree: &Value, design: &Value, source: &str) -> bool {
    if old["source"] != source || !old["inventory"].is_object() {
        return false;
    }
    ids(old)
        .and_then(|v| inventory(&v, tree, design, source))
        .is_some_and(|v| v == old["inventory"])
}
fn output_key(design: &Value, inventory: &Value) -> String {
    let Some(ids) = inventory["features"].as_array() else {
        return String::new();
    };
    let sketches = design["sketches"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| ids.contains(&s["id"]))
        .map(|s| {
            json!([
                s["id"],
                s["curves"],
                s["points"],
                s["constraints"],
                s["profiles"],
                s["plane"],
                s["status"]
            ])
        })
        .collect::<Vec<_>>();
    digest(&json!(sketches))
}

fn edited(old: &Value, design: &Value) -> bool {
    !old.is_null() && old["output_key"] != output_key(design, &old["inventory"])
}

fn stamp(old: &Value, design: &Value) -> String {
    digest(&json!([old, design["revision"]]))
}
pub(super) fn defaults(patches: &mut serde_json::Map<String, Value>) {
    patches.insert("output_action".into(),json!({"choices":["Generate as new","Cancel"],"hint":"Replacement unavailable without a verified previous result."}));
    patches.insert("replace_revision".into(), json!({"visible":false}));
    patches.insert("confirm_replace".into(), json!({"visible":false}));
}
fn output_status(changed: bool, edited: Option<bool>) -> String {
    let mut messages = Vec::new();
    match edited {
        Some(true) => messages.push("Edited output detected. Generate as new to keep manual changes."),
        None => messages.push("Large design. Live edit check deferred. Check manual edits before replacing. Preview and Run verify ownership."),
        Some(false) if !changed => messages.push("Last generated settings match. Check for manual edits."),
        Some(false) => {}
    }
    if changed {
        messages.push("Stale: source or settings changed. Run to regenerate.");
    }
    messages.join(" ")
}

pub(super) fn dialog(
    p: &Value,
    patches: &mut serde_json::Map<String, Value>,
    old: &Value,
    design: &Value,
    body: &Value,
) {
    if old.is_null() {
        return;
    }
    let name = body["name"].as_str().unwrap_or_default();
    let deferred = design["deferred"] == true;
    let known = if deferred {
        old["source"] == name && ids(old).is_some() && old["inventory"].is_object()
    } else {
        tree().is_ok_and(|t| verified(old, &t, design, name))
    };
    let changed = old["source_key"] != source_key(body) || old["settings"] != settings_key(p);
    let status = if known {
        output_status(
            changed,
            if deferred {
                None
            } else {
                Some(edited(old, design))
            },
        )
    } else {
        "Ownership uncertain or components changed. Keep existing work and generate as new."
            .to_owned()
    };
    let target = old["output"].as_str().unwrap_or("previous output");
    let target = format!(
        "{}{}",
        target,
        old["layout"]
            .as_str()
            .map(|s| format!(" and {s}"))
            .unwrap_or_default()
    );
    let hint = format!(
        "{status} Last output: {target}. Source: {}.",
        name.chars().take(100).collect::<String>()
    );
    let mut options = vec!["Generate as new", "Cancel"];
    if known {
        options.insert(1, "Replace previous");
    }
    patches.insert(
        "output_action".into(),
        json!({"choices":options,"hint":hint}),
    );
    let replace = known && p["output_action"] == "Replace previous";
    let token = stamp(old, design);
    let expired = p["confirm_replace"] == true
        && (!replace
            || p["replace_revision"]
                .as_str()
                .is_some_and(|v| !v.is_empty() && v != token));
    let mut confirm = json!({"visible":replace,"hint":if expired{"Confirmation expired. Clear it and review the current design."}else{"This removes the last generated slice component and its sheet layout, including edits."}});
    if expired {
        confirm["value"] = json!(false)
    }
    patches.insert("confirm_replace".into(), confirm);
    patches.insert(
        "replace_revision".into(),
        json!({"visible":false,"value":if expired{"expired"}else{&token}}),
    );
}
fn previous_paths(old: &Value, tree: &Value) -> Option<Vec<[u64; 1]>> {
    ids(old)?
        .into_iter()
        .map(|id| {
            let placement = &component(tree, id)?["occurrences"][0];
            if placement["parent"] != 0 {
                return None;
            }
            Some([placement["id"].as_u64()?])
        })
        .collect()
}

pub(super) struct Job {
    hide: Vec<[u64; 1]>,
    pub output: String,
    pub source: String,
    key: String,
    settings: String,
    replaced: bool,
    stale: bool,
    edited: bool,
    folded: Option<Value>,
}
impl Job {
    pub fn begin(
        p: &Value,
        old: &Value,
        design: &Value,
        body: &Value,
        preview: bool,
    ) -> Result<Self, PluginError> {
        let source = body["name"]
            .as_str()
            .ok_or_else(|| invalid("body", "Missing source name."))?
            .to_owned();
        let key = source_key(body);
        let settings = settings_key(p);
        let mut t = tree()?;
        let replacing = p["output_action"] == "Replace previous";
        let known = verified(old, &t, design, &source);
        let hide = if known && !preview && !replacing {
            previous_paths(old, &t).unwrap_or_default()
        } else {
            Vec::new()
        };
        let stale = !old.is_null()
            && (old["source_key"] != key
                || old["settings"] != settings
                || edited(old, design)
                || !known);
        if replacing {
            if !known {
                return Err(invalid(
                    "output_action",
                    "Unknown or changed output ownership. Generate as new.",
                ));
            }
            if !preview {
                if p["confirm_replace"] != true || p["replace_revision"] != stamp(old, design) {
                    return Err(invalid(
                        "confirm_replace",
                        "Review the previous output and confirm replacement for this design revision.",
                    ));
                }
                let owned = old["inventory"]["features"].as_array().unwrap();
                let keep = |d: &Value| {
                    d["timeline"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|f| !owned.contains(&f["id"]))
                        .map(|f| json!([f["id"], f["error"], f["suppressed"]]))
                        .collect::<Vec<_>>()
                };
                for id in ids(old).unwrap().into_iter().rev() {
                    checkpoint(true)?;
                    run_json("component.delete", json!({"component":id}))?;
                }
                let after = inspect()?;
                if keep(&after) != keep(design) || source_key(self::source(&after, p, old)?) != key
                {
                    return Err(invalid(
                        "output_action",
                        "Replacement affected other work. Generate as new.",
                    ));
                }
                t = tree()?;
            }
        }
        let names: HashSet<_> = t["components"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|c| {
                c["name"].as_str().into_iter().chain(
                    ["features", "bodies", "sketches"]
                        .into_iter()
                        .flat_map(|k| {
                            c[k].as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str)
                        }),
                )
            })
            .collect();
        let mut n = 1;
        let output = loop {
            let name = if n == 1 {
                OUTPUT_COMPONENT.into()
            } else {
                format!("{OUTPUT_COMPONENT} ({n})")
            };
            let prefix = if n == 1 {
                String::new()
            } else {
                format!("SL{n} ")
            };
            if !names.contains(name.as_str())
                && !names.iter().any(|s| {
                    [
                        "Stack Set ",
                        "Radial R-",
                        "Radial C-",
                        "Radial slot ",
                        "Curved S-",
                        "Spline S-",
                        "Spline C-",
                        "Spline slot ",
                        "Folded ",
                        "Sheet ",
                        "Dowel Hole ",
                        "Interlock ",
                        "SlabLabs working",
                    ]
                    .iter()
                    .any(|base| s.starts_with(&format!("{prefix}{base}")))
                })
            {
                break name;
            }
            n += 1;
        };
        SERIES.set(n);
        let folded = old.get("folded").filter(|s| s["body"] == source).cloned();
        Ok(Self {
            hide,
            output,
            source,
            key,
            settings,
            replaced: replacing && !preview,
            stale,
            edited: edited(old, design),
            folded,
        })
    }
    pub fn require_valid_replacement(&self, review: &str) -> Result<(), PluginError> {
        if self.replaced && review == "blocked" {
            return Err(invalid(
                "output_action",
                "Critical findings. Previous output preserved. Generate as new to inspect the failed geometry.",
            ));
        }
        Ok(())
    }
    pub fn status(&self) -> Value {
        json!({"mode":"Manual","previous_stale":self.stale,"edited_output":self.edited,"replaced":self.replaced,"source":self.source})
    }
    pub fn commit(&self, id: u64, layout: Option<&Value>) -> Result<(), PluginError> {
        let mut ids = vec![id];
        if let Some(layout) = layout {
            ids.push(
                layout["component_id"]
                    .as_u64()
                    .ok_or_else(|| invalid("output_action", "Missing layout identity."))?,
            );
        }
        let d = inspect()?;
        let t = tree()?;
        let inv = inventory(&ids, &t, &d, &self.source);
        let mut record = json!({"schema":1,"source":self.source,"source_key":self.key,"settings":self.settings,"output":self.output,"layout":layout.map(|v|&v["component"]),"revision":d["revision"],"ids":ids,"output_key":output_key(&d,inv.as_ref().unwrap_or(&Value::Null)),"inventory":inv});
        if let Some(folded) = &self.folded {
            record["folded"] = folded.clone();
        }
        checkpoint(true)?;
        if !self.hide.is_empty() {
            run_json(
                "browser.visibility",
                json!({"paths":self.hide,"visible":false}),
            )?;
        }
        run_json("storage.set", json!({"document":record}))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regeneration_reports_independent_warnings() {
        for changed in [false, true] {
            for edited in [Some(false), Some(true), None] {
                let hint = output_status(changed, edited);
                assert_eq!(hint.contains("Stale:"), changed);
                assert_eq!(
                    hint.contains("Edited output detected"),
                    edited == Some(true)
                );
                assert_eq!(hint.contains("deferred"), edited.is_none());
                assert_eq!(
                    hint.contains("settings match"),
                    !changed && edited == Some(false)
                );
            }
        }
    }

    #[test]
    fn regeneration_hides_only_tracked_root_placements() {
        let mut tree = json!({"components":[{"id":7,"occurrences":[{"id":8,"parent":0}]},{"id":9,"occurrences":[{"id":10,"parent":0}]},{"id":11,"occurrences":[{"id":12,"parent":0}]}]});
        let old = json!({"ids":[7,9]});
        assert_eq!(previous_paths(&old, &tree), Some(vec![[8], [10]]));
        assert_eq!(previous_paths(&json!({"ids":[7]}), &tree), Some(vec![[8]]));
        tree["components"][1]["occurrences"][0]["parent"] = json!(11);
        assert!(previous_paths(&old, &tree).is_none());
    }
    #[test]
    fn regeneration_verifies_ids_and_membership() {
        let design = json!({"timeline":[{"name":"plate","id":4}]});
        let mut tree = json!({"components":[{"id":7,"features":["plate"],"sketches":[],"bodies":["slice"],"construction":[],"children":[],"occurrences":[{"id":8}]}]});
        let inv = inventory(&[7], &tree, &design, "box").unwrap();
        let old = json!({"inventory":inv,"source":"box","ids":[7]});
        assert!(verified(&old, &tree, &design, "box"));
        assert!(!verified(&old, &tree, &design, "other"));
        assert!(!verified(
            &old,
            &tree,
            &json!({"timeline":[{"id":9,"name":"plate"}]}),
            "box"
        ));
        tree["components"][0]["sketches"] = json!(["manual"]);
        assert!(!verified(&old, &tree, &design, "box"));
        assert!(!verified(&Value::Null, &tree, &design, "box"));
    }
    #[test]
    fn regeneration_rejects_duplicate_timeline_names() {
        let tree = json!({"components":[{"id":7,"features":["plate"],"sketches":[],"bodies":[],"construction":[],"children":[],"occurrences":[{}]}]});
        let design = json!({"timeline":[{"name":"plate","id":1},{"name":"plate","id":2}]});
        assert!(inventory(&[7], &tree, &design, "box").is_none());
    }

    #[test]
    fn regeneration_detects_source_and_settings_changes() {
        assert_ne!(
            settings_key(&json!({"compensation_mode":"SlabLabs"})),
            settings_key(&json!({"compensation_mode":"External"}))
        );
        let mut p = json!({"distribution":"count","slice_count":3});
        let key = settings_key(&p);
        p["confirm_replace"] = json!(true);
        assert_eq!(key, settings_key(&p));
        p["slice_count"] = json!(4);
        assert_ne!(key, settings_key(&p));
        let mut b = json!({"name":"box","visible":true,"bbox":{"max":[10,2,3]}});
        let initial = source_key(&b);
        b["visible"] = json!(false);
        assert_eq!(initial, source_key(&b));
        b["bbox"]["max"][0] = json!(11);
        assert_ne!(initial, source_key(&b));
    }
}
