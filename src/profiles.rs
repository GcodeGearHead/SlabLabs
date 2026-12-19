use super::*;
use craft::plugin::user_storage;
type ResultOf<T> = Result<T, PluginError>;
const KEY: &str = "profiles-v2";
const MATERIAL: &[(&str, &str)] = &[
    ("materialType", "material_type"),
    ("thicknessMm", "material_thickness_mm"),
    ("kerfMm", "kerf_mm"),
    ("fitAllowanceMm", "fit_tolerance_mm"),
    ("minimumWallMm", "minimum_wall_mm"),
    ("minimumFeatureMm", "minimum_feature_mm"),
    ("minimumPieceMm", "minimum_piece_mm"),
    ("minimumClearanceMm", "minimum_clearance_mm"),
    ("preferredJoint", "preferred_joint"),
    ("grainDirection", "grain_direction"),
    ("allowRotation", "material_rotation"),
    ("notes", "material_notes"),
];
const STOCK: &[(&str, &str)] = &[
    ("widthMm", "sheet_width_mm"),
    ("heightMm", "sheet_height_mm"),
    ("marginMm", "sheet_margin_mm"),
    ("clearanceMm", "part_spacing_mm"),
    ("allowRotation", "stock_rotation"),
];
const SETS: &[&str] = &[
    "distribution",
    "slice_count",
    "spacing_mm",
    "omit_slices_a",
    "rotation_x_deg",
    "rotation_y_deg",
    "rotation_z_deg",
    "set2_enabled",
    "set2_distribution",
    "set2_slice_count",
    "set2_spacing_mm",
    "omit_slices_b",
    "set2_rotation_x_deg",
    "set2_rotation_y_deg",
    "set2_rotation_z_deg",
    "size_mode",
    "size_longest_mm",
    "size_x_mm",
    "size_y_mm",
    "size_z_mm",
    "hollow_model",
    "shell_thickness_mm",
    "repair_limit_mm",
];
const JOINT: &[&str] = &["connect_slices", "rod_diameter_mm", "validate_insertion"];
fn bad(reason: &str) -> PluginError {
    invalid("profile_name", reason)
}
fn text<'a>(p: &'a Value, k: &str) -> &'a str {
    p[k].as_str().unwrap_or("").trim()
}
fn name_ok(s: &str) -> ResultOf<()> {
    if s.trim().is_empty()
        || s != s.trim()
        || s.len() > 96
        || s.chars().any(|c| c.is_control() || "/\\:".contains(c))
    {
        return Err(bad(
            "Use a short, non-empty record name without path separators.",
        ));
    }
    Ok(())
}
fn schema() -> Value {
    serde_json::from_str::<Value>(include_str!("../plugin.json")).unwrap()["runtime"]["entries"][0]
        ["input_schema"]["properties"]
        .take()
}
fn defaults(fields: &Value) -> Value {
    Value::Object(
        fields
            .as_object()
            .unwrap()
            .iter()
            .filter_map(|(k, f)| f.get("default").map(|v| (k.clone(), v.clone())))
            .collect(),
    )
}
fn snapshot(kind: &str, p: &Value) -> ResultOf<Value> {
    let mut data = json!({});
    match kind {
        "material" | "stock" => {
            let pairs = if kind == "material" { MATERIAL } else { STOCK };
            for &(key, field) in pairs {
                data[key] = p[field].clone();
            }
            if kind == "material" {
                if p["preferred_joint"] == "Other" {
                    let custom = text(p, "custom_joint");
                    if custom.is_empty() || custom == "Other" {
                        return Err(invalid("custom_joint", "Enter a custom joint name."));
                    }
                    data["preferredJoint"] = json!(custom);
                }
                if text(&data, "materialType").is_empty() {
                    data["materialType"] = json!("Unspecified");
                }
                data["schemaVersion"] = json!(2);
                data["thicknessMm"] = json!(material_thickness(p)?);
            } else {
                let (w, h) = stock_sheet_size(p)?;
                data["sizing"] = p.get("sheet_sizing").cloned().unwrap_or(json!("Automatic"));
                data["widthMm"] = json!(w);
                data["heightMm"] = json!(h);
            }
        }
        "preset" => {
            let group = |keys: &[&str]| {
                Value::Object(keys.iter().map(|&k| (k.into(), p[k].clone())).collect())
            };
            data = json!({"materialSnapshot":snapshot("material",p)?,"stockSnapshot":snapshot("stock",p)?,
 "mode":if p["set2_enabled"]==true{"interlocked"}else{"stacked"},"sliceSets":group(SETS),"joint":group(JOINT),"nesting":p["nesting_method"],"split":false});
        }
        _ => return Err(bad("Unknown record type.")),
    }
    Ok(data)
}
fn unpack(kind: &str, d: &Value, patch: &mut Value) -> ResultOf<()> {
    match kind {
        "material" | "stock" => {
            let material = kind == "material";
            let pairs = if material { MATERIAL } else { STOCK };
            let extra = material || d.get("sizing").is_some();
            if d.as_object().map(|o| o.len()) != Some(pairs.len() + usize::from(extra)) {
                return Err(bad("Missing or unexpected profile fields."));
            }
            for &(key, field) in pairs {
                patch[field] = d
                    .get(key)
                    .ok_or_else(|| bad("Missing profile field."))?
                    .clone();
            }
            if material {
                if d["schemaVersion"] != 2
                    || text(d, "materialType").is_empty()
                    || text(d, "preferredJoint").is_empty()
                {
                    return Err(bad(
                        "Check material type, preferred joint and schema version.",
                    ));
                }
                if !matches!(
                    text(d, "preferredJoint"),
                    "Automatic" | "Butt" | "Finger" | "Puzzle"
                ) {
                    patch["custom_joint"] = d["preferredJoint"].clone();
                    patch["preferred_joint"] = json!("Other");
                }
                patch["material_profile"] = json!("Custom");
            } else {
                patch["sheet_sizing"] = d.get("sizing").cloned().unwrap_or(json!("Automatic"));
                patch["sheet_preset"] = json!("Custom");
            }
        }
        "preset" => {
            if d.as_object().map(|o| o.len()) != Some(7) || d["split"] != false {
                return Err(bad("Unsupported preset or splitting mode."));
            }
            unpack("material", &d["materialSnapshot"], patch)?;
            unpack("stock", &d["stockSnapshot"], patch)?;
            for (key, keys) in [("sliceSets", SETS), ("joint", JOINT)] {
                if d[key].as_object().map(|o| o.len()) != Some(keys.len()) {
                    return Err(bad("Incomplete or unexpected preset fields."));
                }
                for &field in keys {
                    patch[field] = d[key][field].clone();
                }
            }
            if d["mode"]
                != if patch["set2_enabled"] == true {
                    "interlocked"
                } else {
                    "stacked"
                }
            {
                return Err(bad("Preset mode and slice sets disagree."));
            }
            patch["nesting_method"] = d["nesting"].clone();
        }
        _ => return Err(bad("Unknown profile type.")),
    }
    Ok(())
}
fn validate(kind: &str, d: &Value) -> ResultOf<Value> {
    let mut patch = json!({});
    unpack(kind, d, &mut patch)?;
    let fields = schema();
    for (key, v) in patch.as_object().unwrap() {
        let f = &fields[key];
        let ok = match f["type"].as_str() {
            Some("number" | "integer") => v.as_f64().is_some_and(|x| {
                precise_mm(x)
                    && x >= f["minimum"].as_f64().unwrap_or(f64::NEG_INFINITY)
                    && x <= f["maximum"].as_f64().unwrap_or(f64::INFINITY)
                    && (f["type"] != "integer" || v.as_u64().is_some_and(|n| n <= u32::MAX as u64))
            }),
            Some("string") => {
                v.as_str()
                    .is_some_and(|s| s.len() <= 2048 && !s.chars().any(char::is_control))
                    && f["enum"].as_array().is_none_or(|a| a.contains(v))
            }
            Some("boolean") => v.is_boolean(),
            _ => false,
        };
        if !ok {
            return Err(invalid(
                key,
                "Invalid profile value. Check type, range and units.",
            ));
        }
    }
    if kind != "stock" {
        let width = compensated_width(
            material_thickness(&patch)?,
            patch["fit_tolerance_mm"].as_f64().unwrap(),
            patch["kerf_mm"].as_f64().unwrap(),
        );
        if width <= 0. {
            return Err(bad("Fit and kerf leave no material slot width."));
        }
    }
    if kind != "material" {
        let (w, h) = stock_sheet_size(&patch)?;
        if 2. * patch["sheet_margin_mm"].as_f64().unwrap() >= w.min(h) {
            return Err(bad("Margins leave no usable stock."));
        }
    }
    if kind == "preset" {
        if patch["connect_slices"] == true
            && patch["set2_enabled"] != true
            && compensated_width(
                patch["rod_diameter_mm"].as_f64().unwrap(),
                patch["fit_tolerance_mm"].as_f64().unwrap(),
                patch["kerf_mm"].as_f64().unwrap(),
            ) <= 0.
        {
            return Err(bad("Fit and kerf leave no dowel hole."));
        }
        for key in ["omit_slices_a", "omit_slices_b"] {
            let s = text(&patch, key);
            if !s.is_empty()
                && (!s.chars().all(|c| c.is_ascii_digit() || ", -".contains(c))
                    || s.split(',').any(|v| {
                        let a: Vec<_> = v
                            .trim()
                            .split('-')
                            .map(|x| x.trim().parse::<u32>().unwrap_or(0))
                            .collect();
                        a.len() > 2 || a.contains(&0) || a[0] > a[a.len() - 1]
                    }))
            {
                return Err(invalid(key, "Invalid slice omission range."));
            }
        }
    }
    Ok(patch)
}
fn decode(bytes: &[u8], kind: &str) -> ResultOf<Value> {
    if bytes.len() > 65536 {
        return Err(bad("Profile exceeds 64 KiB."));
    }
    let mut v: Value =
        serde_json::from_slice(bytes).map_err(|_| bad("Expected UTF-8 profile JSON."))?;
    if v.as_object().map(|o| o.len()) != Some(4) || v["kind"] != kind {
        return Err(bad("Unexpected envelope fields or record type."));
    }
    name_ok(v["name"].as_str().unwrap_or_default())?;
    if v["version"] == 1 && kind == "preset" {
        let old = &v["payload"];
        if old["fitConvention"] != "nominal+fit-kerf" || old.as_object().map(|o| o.len()) != Some(7)
        {
            return Err(bad("Cannot establish legacy fit convention."));
        }
        let mut material = old["combined"].clone();
        let mut stock = json!({"sizing":"Automatic"});
        let map = material
            .as_object_mut()
            .ok_or_else(|| bad("Missing combined profile."))?;
        for &(k, _) in STOCK {
            let key = if k == "allowRotation" {
                "stockRotation"
            } else {
                k
            };
            stock[k] = map
                .remove(key)
                .ok_or_else(|| bad("Incomplete legacy stock."))?;
        }
        if material["schemaVersion"] != 1 {
            return Err(bad("Unknown legacy material."));
        }
        material["schemaVersion"] = json!(2);
        v["payload"] = json!({"materialSnapshot":material,"stockSnapshot":stock,"mode":old["mode"],"sliceSets":old["sliceSets"],"joint":old["joint"],"nesting":old["nesting"],"split":old["split"]});
        v["version"] = json!(2);
    }
    if v["version"] != 2 {
        return Err(bad("Unsupported profile version."));
    }
    validate(kind, &v["payload"])?;
    Ok(v)
}

fn library() -> ResultOf<Value> {
    let Some(raw) = user_storage::get(KEY)? else {
        return Ok(json!({"next":1,"records":[]}));
    };
    let v: Value = serde_json::from_str(&raw)
        .map_err(|_| bad("Cannot read saved profiles. Storage left unchanged."))?;
    if !v["records"].is_array() || !v["next"].is_u64() {
        return Err(bad("Invalid saved library. Storage left unchanged."));
    }
    Ok(v)
}
fn index(db: &Value, kind: &str, name: &str) -> Option<usize> {
    db["records"]
        .as_array()?
        .iter()
        .position(|v| v["kind"] == kind && text(v, "name").to_lowercase() == name.to_lowercase())
}
fn selected<'a>(db: &'a Value, p: &Value) -> ResultOf<&'a Value> {
    let i = index(db, text(p, "profile_kind"), text(p, "profile_name"))
        .ok_or_else(|| bad("Choose a saved record from the dropdown."))?;
    Ok(&db["records"][i])
}
fn store(db: &mut Value, p: &Value, kind: &str, name: &str, data: Value) -> ResultOf<Value> {
    name_ok(name)?;
    validate(kind, &data)?;
    let mut name = name;
    let mut target = index(db, kind, name);
    if target.is_some() {
        match text(p, "profile_collision") {
            "Replace" if p["profile_confirm"] == true && p["profile_action"] != "Duplicate" => {}
            "Rename" => {
                name = text(p, "profile_new_name");
                name_ok(name)?;
                target = index(db, kind, name);
                if target.is_some() {
                    return Err(bad("New name already exists."));
                }
            }
            _ => {
                return Err(bad(
                    "Name already exists. To slice without saving, choose None (slice normally). To save edits, confirm Replace or choose Rename.",
                ));
            }
        }
    }
    if target.is_none()
        && db["records"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == kind)
            .count()
            >= 250
    {
        return Err(bad(
            "The selector is full. Export and remove an unused record of this type.",
        ));
    }
    let id = if let Some(i) = target {
        db["records"][i]["id"].clone()
    } else {
        let next = db["next"].as_u64().unwrap();
        db["next"] = json!(
            next.checked_add(1)
                .ok_or_else(|| bad("Library ID limit reached."))?
        );
        json!(next)
    };
    let record = json!({"id":id,"version":2,"name":name,"kind":kind,"payload":data});
    if let Some(i) = target {
        db["records"][i] = record.clone()
    } else {
        db["records"].as_array_mut().unwrap().push(record.clone());
    }
    Ok(record)
}
fn filename<'a>(p: &'a Value, kind: &str) -> ResultOf<&'a str> {
    let file = text(p, "profile_file");
    let suffix = format!(".slablabs-{kind}.json");
    if !file.ends_with(&suffix)
        || file.len() <= suffix.len()
        || file.len() > 160
        || file.starts_with('.')
        || file.contains("..")
        || !file
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c))
    {
        return Err(invalid(
            "profile_file",
            format!("Use a filename such as Sample{suffix} without directories."),
        ));
    }
    Ok(file)
}
const SELECTORS: [(&str, &str); 3] = [
    ("fabrication_preset", "preset"),
    ("material_profile", "material"),
    ("sheet_preset", "stock"),
];
fn saved_id(item: &Value) -> String {
    format!("saved:{}", item["id"])
}
fn choices(db: &Value, kind: &str, management: bool) -> Vec<Value> {
    let mut options = if management {
        vec![json!({"const":"","title":"Select a saved record"})]
    } else {
        match kind {
            "material" => std::iter::once(json!({"const":"Custom","title":"Custom material"}))
                .chain(
                    ["3 mm", "6 mm", "9 mm", "12 mm", "18 mm"]
                        .map(|v| json!({"const":v,"title":format!("{v} (thickness only)")})),
                )
                .collect(),
            "stock" => std::iter::once(json!({"const":"Custom","title":"Custom stock"}))
                .chain(
                    [
                        "400 × 400 mm",
                        "600 × 400 mm",
                        "600 × 600 mm",
                        "1220 × 2440 mm",
                    ]
                    .map(|v| json!({"const":v,"title":format!("{v} (size only)")})),
                )
                .collect(),
            _ => vec![json!({"const":"","title":"None (individual settings)"})],
        }
    };
    for item in db["records"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["kind"] == kind)
    {
        let d = &item["payload"];
        let name = text(item, "name");
        let label = match kind {
            "material" => format!(
                "{name} ({} mm)",
                d["thicknessMm"].as_f64().unwrap_or_default()
            ),
            "stock" => format!(
                "{name} ({} × {} mm)",
                d["widthMm"].as_f64().unwrap_or_default(),
                d["heightMm"].as_f64().unwrap_or_default()
            ),
            _ => name.to_string(),
        };
        options.push(json!({"const":saved_id(item),"title":label}));
    }
    options
}
fn by_id<'a>(db: &'a Value, kind: &str, id: &str) -> ResultOf<&'a Value> {
    db["records"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["kind"] == kind && saved_id(r) == id)
        .ok_or_else(|| bad("Saved selection no longer exists. Choose another record."))
}
fn selected_settings(db: &Value, p: &Value, check: bool) -> ResultOf<Value> {
    let mut settings = json!({});
    let preset = !text(p, "fabrication_preset").is_empty();
    for (key, kind) in SELECTORS {
        if preset != (kind == "preset") {
            continue;
        }
        let id = text(p, key);
        if !id.starts_with("saved:") && !preset {
            continue;
        }
        let record = by_id(db, kind, id)?;
        if check {
            settings.as_object_mut().unwrap().extend(
                validate(kind, &record["payload"])?
                    .as_object()
                    .unwrap()
                    .clone(),
            );
        } else {
            unpack(kind, &record["payload"], &mut settings)?;
        }
        settings[format!("active_{kind}").as_str()] = record["name"].clone();
    }
    Ok(settings)
}
fn selected_hint(data: &Value) -> String {
    let mut details = Vec::new();
    if let Some(t) = data["material_thickness_mm"].as_f64() {
        let category = match text(data, "material_type") {
            "" | "Unspecified" => "Category not set",
            v => v,
        };
        let wall = match data["minimum_wall_mm"].as_f64() {
            Some(x) if x > 0. => format!("{x} mm"),
            _ => "not set".into(),
        };
        details.push(format!(
            "{} · {t} mm thick · Minimum wall {wall}",
            category.chars().take(80).collect::<String>()
        ));
    }
    if let (Some(w), Some(h)) = (
        data["sheet_width_mm"].as_f64(),
        data["sheet_height_mm"].as_f64(),
    ) {
        details.push(format!(
            "Stock {w} × {h} mm ({})",
            text(data, "sheet_sizing")
        ));
    }
    details.join(". ")
}
fn library_fields(
    db: &Value,
    values: &mut Value,
    patches: &mut serde_json::Map<String, Value>,
) -> ResultOf<()> {
    let preset = !text(values, "fabrication_preset").is_empty();
    for (key, kind) in SELECTORS {
        patches.insert(
            key.into(),
            json!({"choices":choices(db,kind,false),"visible":!preset||kind=="preset"}),
        );
    }
    let settings = selected_settings(db, values, false)?;
    if preset || settings.get("active_material").is_some() {
        let field = if preset {
            "fabrication_preset"
        } else {
            "material_profile"
        };
        patches.get_mut(field).unwrap()["hint"] = json!(format!(
            "{}. Choose {} to edit.",
            selected_hint(&settings),
            if preset { "None" } else { "Custom material" }
        ));
    } else {
        patches.get_mut("material_profile").unwrap()["hint"] = json!(
            "Choose a saved material or enter custom values. A thickness alone does not set a minimum wall."
        );
    }
    if settings.get("active_stock").is_some() {
        patches.get_mut("sheet_preset").unwrap()["hint"] =
            json!("Saved stock selected. Choose Custom stock to edit.");
    }
    for (field, v) in settings.as_object().unwrap() {
        values[field] = v.clone();
        if field.starts_with("active_")
            || matches!(field.as_str(), "material_profile" | "sheet_preset")
        {
            continue;
        }
        let show = match field.as_str() {
            "minimum_wall_mm" | "minimum_piece_mm" | "minimum_feature_mm" => {
                v.as_f64().unwrap_or_default() > 0.
            }
            "material_type" => v != "Unspecified" && v != "",
            _ => true,
        };
        patches.insert(
            field.clone(),
            json!({"value":v,"enabled":false,"visible":show}),
        );
    }
    Ok(())
}
pub(super) fn dialog(values: &mut Value, patches: &mut serde_json::Map<String, Value>) -> bool {
    let action = text(values, "profile_action").to_string();
    let saving = matches!(action.as_str(), "Save" | "Save and slice");
    let target = matches!(
        action.as_str(),
        "Rename" | "Duplicate" | "Delete" | "Export" | "Apply" | "Load for editing"
    );
    let transfer = matches!(action.as_str(), "Import" | "Export");
    let write = saving || action == "Import";
    let kind = text(values, "profile_kind").to_string();
    let hint = match action.as_str() {
        "Save and slice" => {
            "Save one named profile and make slices. Undo removes slices but retains the profile."
        }
        "Save" => "Save one profile in SolidCraft without slicing. Export writes a separate file.",
        "Rename" => "Only the library name changes. Category, dimensions and limits stay the same.",
        "Delete" => {
            "Confirm to delete the selected record. Existing preset snapshots are retained."
        }
        "Import" => "Read one profile from the imports folder.",
        "Export" => "Write a copy of the selected record to the exports folder.",
        "Duplicate" => "Copy the record under a new name.",
        _ => "Run slices with the selections under Manufacturing. Saving is optional.",
    };
    let mut menu = json!({"hint":hint});
    if !matches!(
        action.as_str(),
        "Apply" | "Load for editing" | "Cancel" | "List"
    ) {
        menu["choices"] = json!([
            "Use current settings",
            "Save and slice",
            "Rename",
            "Save",
            "Duplicate",
            "Delete",
            "Import",
            "Export"
        ]);
    }
    patches.insert("profile_action".into(), menu);
    for (field, visible) in [
        ("profile_kind", write || target),
        ("profile_target", target),
        ("profile_name", saving),
        (
            "profile_new_name",
            matches!(action.as_str(), "Rename" | "Duplicate")
                || write && values["profile_collision"] == "Rename",
        ),
        ("profile_collision", write),
        (
            "profile_confirm",
            action == "Delete" || write && values["profile_collision"] == "Replace",
        ),
        ("profile_file", transfer),
        ("spacing_auto_reference_mm", false),
        ("set2_spacing_auto_reference_mm", false),
    ] {
        patches.insert(field.into(), json!({"visible":visible}));
    }
    if transfer {
        patches.get_mut("profile_file").unwrap()["hint"] = json!(format!(
            "Use Sample.slablabs-{kind}.json in the approved {} folder.",
            if action == "Import" {
                "imports"
            } else {
                "exports"
            }
        ));
    }
    let db = library().unwrap_or_else(|_| {
        patches.insert(
            "profile_action".into(),
            json!({"hint":"Storage unavailable. Use custom settings for this session."}),
        );
        json!({"records":[]})
    });
    if target {
        patches.get_mut("profile_target").unwrap()["choices"] = json!(choices(&db, &kind, true));
    }
    if library_fields(&db, values, patches).is_err() {
        patches.get_mut("profile_action").unwrap()["hint"] =
            json!("Choose an available saved profile or reset to custom settings.");
    }
    patches.entry("custom_joint").or_insert(json!({}))["visible"] =
        json!(values["preferred_joint"] == "Other");
    !matches!(
        action.as_str(),
        "" | "Use current settings" | "Save and slice" | "Apply"
    )
}
pub(super) fn execute(input: &Value) -> ResultOf<String> {
    if input["output_action"] == "Cancel"
        && matches!(
            text(input, "profile_action"),
            "" | "Use current settings" | "Save and slice" | "Apply"
        )
    {
        return Ok(json!({"cancelled":true,"files":[]}).to_string());
    }
    let mut resolved = input.clone();
    let action = text(input, "profile_action");
    let target = text(input, "profile_target");
    if matches!(
        action,
        "Rename" | "Duplicate" | "Delete" | "Export" | "Apply" | "Load for editing"
    ) && !target.is_empty()
    {
        resolved["profile_name"] =
            by_id(&library()?, text(input, "profile_kind"), target)?["name"].clone();
    }
    if matches!(
        action,
        "" | "Use current settings" | "Save" | "Save and slice"
    ) && SELECTORS
        .iter()
        .any(|(key, _)| text(input, key).starts_with("saved:"))
    {
        let patch = selected_settings(&library()?, input, true)?;
        resolved
            .as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
    }
    let p = &resolved;
    let action = text(p, "profile_action");
    if matches!(action, "" | "Use current settings") {
        return run_stack(p);
    }
    let kind = text(p, "profile_kind");
    if action == "Cancel" {
        return Ok(json!({"cancelled":true}).to_string());
    }
    if action != "Apply" && preview_mode(&run_json("plugin.preview", json!({}))?)? {
        if action == "Save and slice" {
            return run_stack(p);
        }
        return Ok(json!({"preview":true,"action":action}).to_string());
    }
    let mut db = library()
        .map_err(|_| bad("Cannot access profile storage. Use custom settings for this session."))?;
    let name = text(p, "profile_name");
    let result = match action {
        "Apply" | "Load for editing" => {
            let patch = validate(kind, &selected(&db, p)?["payload"])?;
            if action == "Load for editing" {
                return Ok(json!({"settings":patch}).to_string());
            }
            let mut effective = p.clone();
            effective
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            return run_stack(&effective);
        }
        "List" => {
            for item in db["records"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v["kind"] == kind)
            {
                craft::plugin::log::log(
                    craft::plugin::log::Level::Info,
                    &format!("{}: {}", kind, text(item, "name")),
                );
            }
            return Ok(db.to_string());
        }
        "Rename" => {
            let new = text(p, "profile_new_name");
            name_ok(new)?;
            let i =
                index(&db, kind, name).ok_or_else(|| bad("Choose an existing saved record."))?;
            if index(&db, kind, new).is_some_and(|other| other != i) {
                return Err(bad("That name is already in use."));
            }
            db["records"][i]["name"] = json!(new);
            db["records"][i].clone()
        }
        "Delete" => {
            if p["profile_confirm"] != true {
                return Err(bad("Confirm deletion first."));
            }
            let i = index(&db, kind, name).ok_or_else(|| bad("No matching saved record."))?;
            db["records"].as_array_mut().unwrap().remove(i);
            json!({"deleted":name})
        }
        "Duplicate" => {
            let data = selected(&db, p)?["payload"].clone();
            store(&mut db, p, kind, text(p, "profile_new_name"), data)?
        }
        "Save" | "Save and slice" => {
            let mut settings = defaults(&schema());
            settings
                .as_object_mut()
                .unwrap()
                .extend(p.as_object().unwrap().clone());
            let data = snapshot(kind, &settings)?;
            if action == "Save and slice"
                && text(p, "profile_collision") != "Rename"
                && selected(&db, p).is_ok_and(|v| v["payload"] == data)
            {
                craft::plugin::log::log(
                    craft::plugin::log::Level::Info,
                    "Profile already saved. Slicing with current settings.",
                );
                return run_stack(p);
            }
            store(&mut db, p, kind, name, data)?
        }
        "Import" => {
            let bytes = files::read_file("imports", filename(p, kind)?)?;
            let v = decode(&bytes, kind)?;
            store(&mut db, p, kind, text(&v, "name"), v["payload"].clone())?
        }
        "Export" => {
            let mut record = selected(&db, p)?.clone();
            record.as_object_mut().unwrap().remove("id");
            let path = filename(p, kind)?;
            let bytes = record.to_string();
            decode(bytes.as_bytes(), kind)?;
            files::write_file("exports", path, bytes.as_bytes())?;
            return Ok(json!({"file":path,"record":record}).to_string());
        }
        _ => return Err(bad("Unknown profile action.")),
    };
    let raw = db.to_string();
    if raw.len() > 65000 {
        return Err(bad(
            "Profile storage full. Export and remove unused records.",
        ));
    }
    user_storage::set(KEY, &raw)?;
    if action == "Save and slice" {
        return run_stack(p);
    }
    if action == "Save" {
        craft::plugin::log::log(
            craft::plugin::log::Level::Info,
            "Profile saved without slicing. Select it under Manufacturing to generate geometry.",
        );
    }
    let msg = format!(
        "{action} complete: {}",
        result["name"].as_str().unwrap_or(name)
    );
    craft::plugin::log::log(craft::plugin::log::Level::Info, &msg);
    Ok(result.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_sizing_round_trips_and_older_records_default_to_automatic() {
        let mut p = defaults(&schema());
        p["sheet_sizing"] = json!("Fixed");
        p["sheet_width_mm"] = json!(80);
        for kind in ["stock", "preset"] {
            let mut data = snapshot(kind, &p).unwrap();
            let patch = validate(kind, &data).unwrap();
            assert_eq!(patch["sheet_sizing"], "Fixed");
            assert_eq!(patch["sheet_width_mm"], 80.);
            let stock = if kind == "stock" {
                &mut data
            } else {
                &mut data["stockSnapshot"]
            };
            stock.as_object_mut().unwrap().remove("sizing");
            assert_eq!(validate(kind, &data).unwrap()["sheet_sizing"], "Automatic");
        }
    }

    #[test]
    fn profiles_round_trip_and_isolate() {
        let mut p = defaults(&schema());
        p["body"] = json!("private");
        p["fit_tolerance_mm"] = json!(-0.15);
        p["material_profile"] = json!("6 mm");
        p["sheet_preset"] = json!("600 × 400 mm");
        p["acknowledge_warnings"] = json!(true);
        for kind in ["material", "stock", "preset"] {
            let payload = snapshot(kind, &p).unwrap();
            let v = json!({"name":"Example","kind":kind,"version":2,"payload":payload});
            let decoded = decode(v.to_string().as_bytes(), kind).unwrap();
            let patch = validate(kind, &decoded["payload"]).unwrap();
            assert!(patch.get("body").is_none() && patch.get("acknowledge_warnings").is_none());
            if kind != "stock" {
                assert_eq!(patch["material_thickness_mm"], 6.);
                assert_eq!(patch["fit_tolerance_mm"], -0.15)
            } else {
                assert!(patch.get("kerf_mm").is_none())
            }
            if kind != "material" {
                assert_eq!(patch["sheet_width_mm"], 600.)
            } else {
                assert!(patch.get("sheet_width_mm").is_none())
            }
            let mut bad = v.clone();
            bad["payload"]["body"] = json!("injected");
            assert!(decode(bad.to_string().as_bytes(), kind).is_err());
        }
    }
    #[test]
    fn profiles_select_material_and_stock_independently() {
        let mut p = defaults(&schema());
        p["material_type"] = json!("Birch");
        p["material_thickness_mm"] = json!(6);
        p["sheet_width_mm"] = json!(600);
        let mut db = json!({"next":1,"records":[]});
        for kind in ["material", "stock", "preset"] {
            store(&mut db, &p, kind, "Six", snapshot(kind, &p).unwrap()).unwrap();
        }
        let mut form = json!({"material_profile":"saved:1","sheet_preset":"saved:2"});
        let mut patches = serde_json::Map::new();
        library_fields(&db, &mut form, &mut patches).unwrap();
        assert_eq!(form["material_type"], "Birch");
        assert_eq!(form["sheet_width_mm"], 600.);
        assert_eq!(patches["minimum_wall_mm"]["visible"], false);
        assert!(
            patches["material_profile"]["hint"]
                .as_str()
                .unwrap()
                .contains("wall not set")
        );
        assert!(patches["material_profile"].get("value").is_none());
        let stock = selected_settings(&db, &json!({"sheet_preset":"saved:2"}), true).unwrap();
        assert!(stock.get("material_type").is_none());
        let preset =
            selected_settings(&db, &json!({"fabrication_preset":"saved:3"}), true).unwrap();
        assert_eq!(preset["material_type"], "Birch");
        assert_eq!(preset["sheet_width_mm"], 600.);
        assert!(selected_settings(&db, &json!({"sheet_preset":"saved:1"}), true).is_err());
    }

    #[test]
    fn profiles_joint_menu_preserves_custom_names() {
        let mut p = defaults(&schema());
        for joint in ["Automatic", "Butt", "Finger", "Puzzle", "Custom seam"] {
            p["preferred_joint"] = json!(joint);
            let d = snapshot("material", &p).unwrap();
            let patch = validate("material", &d).unwrap();
            assert_eq!(snapshot("material", &patch).unwrap(), d);
        }
    }

    #[test]
    fn profiles_legacy_requires_known_calibration() {
        let mut p = defaults(&schema());
        p["fit_tolerance_mm"] = json!(-0.15);
        let expected = snapshot("preset", &p).unwrap();
        let mut legacy = expected.clone();
        let obj = legacy.as_object_mut().unwrap();
        let mut material = obj.remove("materialSnapshot").unwrap();
        material["schemaVersion"] = json!(1);
        let stock = obj.remove("stockSnapshot").unwrap();
        for (k, v) in stock.as_object().unwrap() {
            if k == "sizing" {
                continue;
            }
            material[if k == "allowRotation" {
                "stockRotation"
            } else {
                k
            }] = v.clone();
        }
        legacy["combined"] = material;
        let mut doc = json!({"name":"Calibrated","version":1,"kind":"preset","payload":legacy});
        assert!(decode(doc.to_string().as_bytes(), "preset").is_err());
        doc["payload"]["fitConvention"] = json!("nominal+fit-kerf");
        let migrated = decode(doc.to_string().as_bytes(), "preset").unwrap();
        assert_eq!(migrated["payload"], expected);
        assert_eq!(migrated["version"], 2);
    }

    #[test]
    fn profiles_rollback_and_collision() {
        let p = defaults(&schema());
        let stock = snapshot("stock", &p).unwrap();
        let mut db = json!({"next":1,"records":[]});
        store(&mut db, &p, "stock", "oak", stock.clone()).unwrap();
        let before = db.clone();
        assert!(store(&mut db, &p, "stock", "OAK", stock.clone()).is_err());
        let mut broken = stock.clone();
        broken["marginMm"] = json!(200.);
        assert!(store(&mut db, &p, "stock", "bad", broken).is_err());
        assert_eq!(before, db);
        store(
            &mut db,
            &json!({"profile_collision":"Rename","profile_new_name":"Pine"}),
            "stock",
            "oak",
            stock.clone(),
        )
        .unwrap();
        assert_eq!(db["records"].as_array().unwrap().len(), 2);
        assert!(filename(&json!({"profile_file":"../x.slablabs-stock.json"}), "stock").is_err());
    }
}
