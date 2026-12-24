//! The boundary of a faulted group in interfaces mode is the field at the restored contacts.
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use std::sync::Arc;

#[test]
fn the_levels_of_a_faulted_group_use_the_restored_contacts() {
    // a vertical fault at x = 500 with a throw of 200; flat contacts at z = 400 and 600 east
    let mut data = Vec::new();
    for i in 0..10 {
        for y in [200, 500, 800] {
            let x = 50 + 100 * i;
            let drop = if x > 500 { 0 } else { 200 };
            for (unit, z) in [("b", 400), ("c", 600)] {
                data.push(format!(
                    r#"[{x},{y},{},null,null,"{unit}","base",null,null,null,null]"#,
                    z - drop
                ));
            }
            data.push(format!(
                r#"[{x},{y},{},null,null,"b","orientation",0,0,1,"normal"]"#,
                400 - drop
            ));
        }
    }
    for (y, z) in [(100, 200), (500, 500), (900, 800)] {
        data.push(format!(
            r#"[500,{y},{z},0,"f",null,null,null,null,null,null]"#
        ));
    }
    let text = format!(
        r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{
        "bounding_box":{{"origin":[0,0,0],"maximum":[1000,1000,1000],"nsteps":[20,20,20]}},
        "data_source":{{"kind":"inline","dataframe":{{
            "columns":["X","Y","Z","val","feature_name","unit","kind","vx","vy","vz","vector_type"],
            "index":[{}],"data":[{}]}}}},
        "history":[{{"kind":"basement","enabled":false}},
            {{"kind":"unit","name":"a","group":{{"name":"g","settings":{{"nelements":3000}}}}}},
            {{"kind":"unit","name":"b"}},{{"kind":"unit","name":"c"}},
            {{"kind":"fault","feature":"f"}}],
        "features":[{{"kind":"fault","name":"f","displacement":200,
            "profile":{{"type":"displacement","scale":1.0,"gx":{{"type":"composite",
                "positive":{{"type":"ones"}},"negative":{{"type":"zeros"}}}},
                "gy":{{"type":"ones"}},"gz":{{"type":"ones"}}}},
            "settings":{{"nelements":3000,"fault_center":[500,500,500],
                "fault_normal_vector":[-1,0,0],"fault_slip_vector":[0,0,1],
                "major_axis":4000,"minor_axis":4000,"intermediate_axis":4000}}}}]}}}}"#,
        (0..data.len())
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(","),
        data.join(",")
    );
    let options = LoadOptions::default();
    let mut model =
        Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options).unwrap();
    let report = model.update().unwrap();
    let boundaries = &report.groups[0].boundaries;
    let step = boundaries[2].value - boundaries[1].value;
    let values = model.evaluate_feature("g", &[750.0, 500.0, 400.0, 250.0, 500.0, 200.0]);
    for v in values.unwrap() {
        assert!(
            (v - boundaries[1].value).abs() < 0.05 * step,
            "{v}: {boundaries:?}"
        );
    }
    assert!(boundaries[1].spread < 0.1 * step, "{boundaries:?}");
}
