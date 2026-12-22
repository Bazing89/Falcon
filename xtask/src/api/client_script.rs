use falcon_api::kiapi::board::commands as bc;
use falcon_api::kiapi::common::commands as cmd;
use falcon_api::kiapi::common::types as ct;
use falcon_api::kiapi::common::ApiStatusCode;
use falcon_api::nng::RequestClient;
use falcon_engine::pcb::track::BoardTrack;

use super::common_script::pcb_document;
use super::pairs_script::ask;
use super::{error, ok, request, Snapshot, Tally};

pub fn run(tally: &mut Tally, client: &mut RequestClient, name: &str, snapshot: &Snapshot, token: &str) {
    let document = pcb_document(snapshot);
    let header = Some(ct::ItemHeader { document: Some(document.clone()), container: None, field_mask: None });

    let binary = ask::<_, cmd::PathResponse>(client, token, &cmd::GetKiCadBinaryPath { binary_name: "pcbnew".to_string() });
    let program = if cfg!(windows) { "pcbnew.exe" } else { "pcbnew" };
    let found = matches!(&binary, Ok(answer) if std::path::Path::new(&answer.path).file_name().is_some_and(|file| file == program));
    tally.check(name, "GetKiCadBinaryPath", found, || format!("{binary:?}"));

    let mut send = |tally: &mut Tally, label: &str, bytes: Vec<u8>, expected| {
        let got = client.request(&bytes).unwrap_or_else(|e| panic!("{name}: {label}: {e}"));
        tally.response(name, label, &got, &expected);
    };
    let headless = |what: &str| error(token, ApiStatusCode::AsUnimplemented, &format!("{what} needs the editor of Falcon: `falcon api serve` has no tool manager"));
    let action = request(token, &cmd::RunAction { action: "pcbnew.Control.zoomFitScreen".to_string() });
    send(tally, "RunAction (headless)", action, headless("RunAction"));
    let interactive = request(token, &bc::InteractiveMoveItems { board: Some(document.clone()), items: Vec::new() });
    send(tally, "InteractiveMoveItems (headless)", interactive, headless("InteractiveMoveItems"));
    let clear = || request(token, &cmd::ClearSelection { header: header.clone() });
    let save_selection = || request(token, &cmd::SaveSelectionToString {});
    send(tally, "ClearSelection (before SaveSelectionToString)", clear(), ok(token, &()));
    send(tally, "SaveSelectionToString (empty)", save_selection(), ok(token, &cmd::SavedSelectionResponse::default()));

    let tracks = &snapshot.board.tracks;
    let segments: Vec<ct::Kiid> = tracks
        .iter()
        .filter(|track| matches!(track, BoardTrack::Track(segment) if segment.mid.is_none()))
        .filter(|track| tracks.iter().filter(|other| other.uuid() == track.uuid()).count() == 1)
        .take(2)
        .map(|track| ct::Kiid { value: track.uuid().to_string() })
        .collect();
    if segments.is_empty() {
        return;
    }
    let count = segments.len();
    let added = ask::<_, cmd::SelectionResponse>(client, token, &cmd::AddToSelection { header: header.clone(), items: segments });
    let saved = added.and_then(|_| ask::<_, cmd::SavedSelectionResponse>(client, token, &cmd::SaveSelectionToString {}));
    let holds = matches!(&saved, Ok(answer) if answer.contents.starts_with("(kicad_pcb") && answer.contents.matches("(segment").count() == count);
    tally.check(name, "SaveSelectionToString (the selected tracks)", holds, || format!("{count} tracks selected, {:?}", saved.map(|answer| answer.contents.len())));
    let cleared = ask::<_, ()>(client, token, &cmd::ClearSelection { header: header.clone() });
    tally.check(name, "ClearSelection (after SaveSelectionToString)", cleared.is_ok(), || format!("{cleared:?}"));
}
