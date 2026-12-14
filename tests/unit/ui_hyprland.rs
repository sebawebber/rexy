use super::*;
use serde_json::json;

fn client() -> Value {
    json!({
        "pid": process::id(), "class": "dev.rexy.client", "address": "0xabc",
        "floating": false, "workspace": {"name": "1"}, "tags": [], "fullscreen": 0
    })
}

fn window(client: Value, decorate: bool, rounding: i32, power: f32) -> Corners {
    let mut other = client.clone();
    other["class"] = json!("other");
    other["address"] = json!("0xdef");
    resolve(|command| {
        Some(match command {
            "j/clients" => json!([other, client, other]).to_string(),
            "getprop address:0xabc decorate" => decorate.to_string(),
            "getprop address:0xabc rounding" => rounding.to_string(),
            "getprop address:0xabc rounding_power" => format!("{power}\n"),
            _ => panic!("{command}"),
        })
    })
    .unwrap()
}

#[test]
fn before_mapping_use_global_options_then_follow_the_client() {
    let global = resolve(|command| {
        Some(
            match command {
                "j/clients" => r#"[{"pid":0,"class":"dev.rexy.client"}]"#,
                "j/getoption decoration:rounding" => r#"{"int":15,"set":true}"#,
                "j/getoption decoration:rounding_power" => r#"{"float":3.1,"set":true}"#,
                _ => panic!("{command}"),
            }
            .into(),
        )
    });
    let normal = [Corner { radius: 23.25, power: 3.1 }; 4];
    assert_eq!(global, Some(normal));
    assert_eq!(window(client(), true, 15, 3.1), normal);
    assert!(refreshes(b"openwindow>>abc,1,dev.rexy.client,rexy"));
    assert!(!refreshes(b"windowtitle>>abc"));
}

#[test]
fn only_tiled_quake_and_floating_titlebars_square_the_top() {
    let round = Corner { radius: 24.0, power: 2.0 };
    let bottom = [Corner::SQUARE, Corner::SQUARE, round, round];
    let mut quake = client();
    quake["workspace"]["name"] = json!("special:qconsole");
    assert_eq!(window(quake.clone(), true, 24, 2.0), bottom);
    quake["floating"] = json!(true);
    assert_eq!(window(quake, true, 24, 2.0), [round; 4]);
    let mut titled = client();
    titled["tags"] = json!(["other", "omarchy-titlebar*"]);
    assert_eq!(window(titled.clone(), true, 24, 2.0), [round; 4]);
    titled["floating"] = json!(true);
    assert_eq!(window(titled, true, 24, 2.0), bottom);
}

#[test]
fn fullscreen_and_undecorated_windows_are_square() {
    let mut full = client();
    full["fullscreen"] = json!(2);
    assert_eq!(window(full, true, 15, 3.1), [Corner::SQUARE; 4]);
    assert_eq!(window(client(), false, 15, 3.1), [Corner::SQUARE; 4]);
    assert_eq!(window(client(), true, 0, 2.0), [Corner::SQUARE; 4]);
}

#[test]
fn invalid_title_bytes_do_not_stop_corner_updates() {
    let mut events = &b"windowtitle>>abc,\xff\nopenwindow>>abc,1,other,\xfe\nworkspace>>2\n"[..];
    let mut buf = Vec::new();
    assert!(!refreshes(read_event(&mut events, &mut buf).unwrap()));
    assert!(refreshes(read_event(&mut events, &mut buf).unwrap()));
    assert!(refreshes(read_event(&mut events, &mut buf).unwrap()));
    assert!(read_event(&mut events, &mut buf).is_none());
}

#[test]
fn boolean_fullscreen_and_optional_client_fields_preserve_corners() {
    let mut entry = client();
    entry["fullscreen"] = json!(true);
    entry.as_object_mut().unwrap().remove("floating");
    entry.as_object_mut().unwrap().remove("tags");
    assert_eq!(window(entry.clone(), true, 15, 3.1), [Corner::SQUARE; 4]);
    entry["fullscreen"] = json!(false);
    let normal = [Corner { radius: 23.25, power: 3.1 }; 4];
    assert_eq!(window(entry.clone(), true, 15, 3.1), normal);
    entry["floating"] = Value::Null;
    assert_eq!(window(entry.clone(), true, 15, 3.1), normal);
    entry["floating"] = json!(true);
    assert_eq!(window(entry.clone(), true, 15, 3.1), normal);
    entry["tags"] = Value::Null;
    assert_eq!(window(entry, true, 15, 3.1), normal);
}
