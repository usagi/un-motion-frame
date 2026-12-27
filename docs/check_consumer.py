"""Downstream smoke test for the five package archives, without application settings."""
import os
from pathlib import Path
import subprocess
import tempfile
import sys

root=Path(__file__).resolve().parents[1]
out=Path(os.environ.get("CARGO_TARGET_DIR", root/"target/review")).resolve()
(root/"target/tmp").mkdir(parents=True,exist_ok=True)
packages=out/"package"
with tempfile.TemporaryDirectory(prefix="unmf-consumer-",dir=root/"target/tmp") as folder:
    p=Path(folder)
    (p/"PURPOSE").write_text("UNMF disposable downstream probe, fresh Cargo home and lock.")
    manifest=f"""[workspace]
[package]
name="unmf-downstream"
version="0.0.0"
edition="2024"
publish=false
[[bin]]
name="unmf-downstream"
path="main.rs"
[dependencies]
un-motion-frame="=2.0.0"
un-motion-frame-zenoh={{version="=2.0.0",features=["local-pipe"]}}
un-motion-frame-migrate="=2.0.0"
un-link-session="=0.1.0"
un-motion-frame-link="=0.1.0"
[patch.crates-io]
un-motion-frame-migrate={{path="{packages.as_posix()}/un-motion-frame-migrate-2.0.0"}}
un-link-session={{path="{packages.as_posix()}/un-link-session-0.1.0"}}
un-motion-frame-link={{path="{packages.as_posix()}/un-motion-frame-link-0.1.0"}}
un-motion-frame={{path="{packages.as_posix()}/un-motion-frame-2.0.0"}}
un-motion-frame-zenoh={{path="{packages.as_posix()}/un-motion-frame-zenoh-2.0.0"}}
"""
    (p/"main.rs").write_text("""use un_motion_frame::{UNMotionFrame,live::*};
use un_motion_frame_zenoh::{decode_live,encode_live,local::{Place,Role,open_in}};
fn main(){
 let mut f=UNMotionFrame::new(1);
 f.sender_id=Some("consumer".into());
 let v=LiveFrame::new(f,Controls::default()).unwrap();
 assert_eq!(decode_live(&encode_live(&v)).unwrap(),v);
 assert!(un_motion_frame_migrate::plan(&[]).unwrap().is_empty());
 assert_eq!(un_motion_frame_link::motion::UNMotionFrame::new(1).header.version_major,2);
 let place=Place::new(format!("unmf-downstream-{}",std::process::id()),2).unwrap();
 let local=open_in(&place,&[],Role::Receiver,None).unwrap();
 let _: &un_link_session::Session = &local.session;
 println!("isolated live roundtrip and local receiver OK");
}
""")
    env=os.environ.copy()
    if "--cached" not in sys.argv:
        env["CARGO_HOME"]=str(p/"cargo")
    (p/"Cargo.toml").write_text(manifest,encoding="utf-8")
    subprocess.run(["cargo","run","--quiet","--target-dir",str(out),"-j","3"],env=env,cwd=p,check=True)
    tree=subprocess.check_output(["cargo","tree","--locked","--edges","normal","--prefix","none"],cwd=p,env=env,encoding="utf8")
    assert "un-link v1.0.1" in tree
    assert not any(line.startswith(("zenoh ","zenoh-")) for line in tree.splitlines())
