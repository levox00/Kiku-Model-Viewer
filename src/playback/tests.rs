use super::*;
use std::fs;
use std::path::PathBuf;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("viewer-test-{:016x}", rand::random::<u64>()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn put(&self, file: &str, data: Value) {
        fs::write(self.0.join(file), data.to_string()).unwrap();
    }

    fn open(&self, refs: Value) -> Result<Playback> {
        self.put(
            "sample.model3.json",
            json!({"Version":3, "FileReferences":refs}),
        );
        Playback::new(
            &self.0.join("sample.model3.json"),
            &json!([
                {"id":"ParamAngleX","min":-30,"max":30,"default":0},
                {"id":"ParamEyeLOpen","min":0,"max":1,"default":1},
                {"id":"ParamEyeBallX","min":-1,"max":1,"default":0},
                {"id":"ParamHairFront","min":-1,"max":1,"default":0},
                {"id":"ParamBreath","min":0,"max":1,"default":0},
                {"id":"ParamMouthOpenY","min":0,"max":1,"default":0}
            ]),
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for file in fs::read_dir(&self.0).unwrap().flatten() {
            let _ = fs::remove_file(file.path());
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn pose_and_tracking_are_atomic() -> Result<()> {
    let mut p = Fixture::new().open(json!({}))?;
    p.command(&json!({"op":"track", "values":{"FaceAngleX":15,"MouthOpen":0.5}}))?;
    let before = p.step(0.0);
    assert_eq!(before["ParamAngleX"], 15.0);
    assert_eq!(before["ParamMouthOpenY"], 0.5);
    for invalid in [
        json!({"op":"pose","reset":true,"values":{"ParamAngleX":1, "ParamBreath":7}}),
        json!({"op":"pose","values":{"ParamAngleX":"1"}}),
        json!({"op":"track","values":{"FaceAngleX":1,"Missing":7}}),
        json!({"op":"audio","amplitude":1.1}),
        json!({"op":"playback","idle":true,"physics":true}),
    ] {
        assert!(p.command(&invalid).is_err());
        assert_eq!(before, p.step(0.0));
    }
    p.command(&json!({"op":"pose","values":{"ParamAngleX":-5}}))?;
    assert_eq!(p.step(0.0)["ParamMouthOpenY"], 0.5);
    p.command(&json!({"op":"reset"}))?;
    assert_eq!(p.step(0.0)["ParamAngleX"], 0.0);
    Ok(())
}

#[test]
fn motion_and_expression_from_paired_profile() -> Result<()> {
    let f = Fixture::new();
    f.put(
        "sample.vtube.json",
        json!({
            "FileReferences":{"Model":"sample.model3.json"},
            "Hotkeys":[{"Name":"Start","Action":"TriggerAnimation","File":"turn.motion3.json"},
                       {"Name":"Smile","Action":"ToggleExpression","File":"smile.exp3.json"}],
            "ParameterSettings":[{"Input":"Yaw","OutputLive2D":"ParamAngleX","InputRangeLower":0,
                "InputRangeUpper":1,"OutputRangeLower":30,"OutputRangeUpper":-30,"ClampInput":true}]
        }),
    );
    f.put(
        "turn.motion3.json",
        json!({
            "Version":3,"Meta":{"Duration":1,"Fps":30,"Loop":false},
            "Curves":[{"Target":"Parameter","Id":"ParamAngleX","Segments":[0,0,0,1,30]}]
        }),
    );
    f.put(
        "smile.exp3.json",
        json!({"Type":"Live2D Expression","Parameters":[
            {"Id":"ParamAngleX","Value":0,"Blend":"Multiply"},
            {"Id":"ParamMouthOpenY","Value":1,"Blend":"Overwrite"},
            {"Id":"ParamBreath","Value":0.4,"Blend":"Add"}
        ]}),
    );
    let mut p = f.open(json!({"Motions":{"Motion":[{"File":"turn.motion3.json"}]}}))?;
    p.command(&json!({"op":"track","values":{"Yaw":0.25}}))?;
    assert_eq!(p.step(0.0)["ParamAngleX"], 15.0);
    p.command(&json!({"op":"hotkey","name":"Start"}))?;
    p.command(&json!({"op":"expression","name":"smile","weight":0.5}))?;
    let mid = p.step(0.5);
    assert_eq!(mid["ParamAngleX"], 7.5);
    assert_eq!(mid["ParamMouthOpenY"], 0.5);
    assert_eq!(mid["ParamBreath"], 0.2);
    p.command(&json!({"op":"hotkey","name":"Smile"}))?;
    p.command(&json!({"op":"playback","time":0.25,"playing":false}))?;
    let paused = p.status();
    assert!(p
        .command(&json!({"op":"playback","playing":true,"time":9}))
        .is_err());
    assert_eq!(paused, p.status());
    assert_eq!(p.step(0.5)["ParamAngleX"], 7.5);
    p.command(&json!({"op":"motion","name":"turn","loop":true}))?;
    p.command(&json!({"op":"playback","speed":2}))?;
    assert_eq!(p.step(0.625)["ParamAngleX"], 7.5);
    Ok(())
}

#[test]
fn idle_and_audio_return_to_rest() -> Result<()> {
    let mut p = Fixture::new().open(json!({}))?;
    p.command(&json!({"op":"playback","idle":true,"time":3.5}))?;
    let idle = p.step(0.0);
    assert!(idle["ParamEyeLOpen"] < 0.001);
    assert!(idle["ParamEyeBallX"].abs() > 0.001);
    assert!(idle["ParamBreath"] > 0.01);
    p.command(&json!({"op":"stop"}))?;
    p.command(&json!({"op":"pose","values":{"ParamMouthOpenY":0.2}}))?;
    p.command(&json!({"op":"audio","amplitude":1}))?;
    assert!(p.running());
    let first = p.step(0.016)["ParamMouthOpenY"];
    let next = p.step(0.016)["ParamMouthOpenY"];
    assert!(first > 0.2 && next > first && next < 1.0);
    assert_eq!(p.step(1.0)["ParamMouthOpenY"], 0.2);
    assert!(!p.running());
    Ok(())
}

#[test]
fn physics_impulse_and_reset() -> Result<()> {
    let f = Fixture::new();
    let range = json!({"Minimum":-10,"Default":0,"Maximum":10});
    f.put("chain.physics3.json", json!({
        "Version":3,
        "Meta":{"PhysicsSettingCount":1,"TotalInputCount":1,"TotalOutputCount":1,"VertexCount":2,
                "Fps":60,"EffectiveForces":{"Gravity":{"X":0,"Y":-1},"Wind":{"X":0,"Y":0}}},
        "PhysicsSettings":[{"Id":"chain",
            "Input":[{"Source":{"Target":"Parameter","Id":"ParamAngleX"},"Weight":100,"Type":"X","Reflect":false}],
            "Output":[{"Destination":{"Target":"Parameter","Id":"ParamHairFront"},"Weight":100,"Type":"Angle",
                       "Reflect":false,"VertexIndex":1,"Scale":1}],
            "Vertices":[
                {"Position":{"X":0,"Y":0},"Mobility":1,"Delay":1,"Acceleration":1,"Radius":0},
                {"Position":{"X":0,"Y":10},"Mobility":0.85,"Delay":0.75,"Acceleration":1,"Radius":10}
            ],"Normalization":{"Position":range,"Angle":range}
        }]
    }));
    let mut p = f.open(json!({"Physics":"chain.physics3.json"}))?;
    assert_eq!(p.info()["physicsGroups"], 1);
    p.command(&json!({"op":"playback","physics":true}))?;
    p.step(0.1);
    p.command(&json!({"op":"pose","values":{"ParamAngleX":20}}))?;
    let pose = p.step(0.05);
    assert!(pose["ParamHairFront"].abs() > 0.0001);
    assert_eq!(pose, p.step(0.0));
    p.command(&json!({"op":"reset"}))?;
    assert_eq!(p.step(0.0)["ParamHairFront"], 0.0);
    Ok(())
}

#[test]
fn invalid_sidecars_are_isolated() -> Result<()> {
    let f = Fixture::new();
    let p = f.open(json!({"Physics":"../other.physics3.json",
        "Motions":{"Motion":[{"File":"C:/bad.motion3.json"},{"File":"other.json"}]}}))?;
    assert_eq!(p.info()["warnings"].as_array().unwrap().len(), 3);
    assert_eq!(p.info()["motions"], json!([]));
    f.put(
        "sample.vtube.json",
        json!({"FileReferences":{"Model":"different.model3.json"}}),
    );
    assert!(f.open(json!({})).is_err());
    Ok(())
}
