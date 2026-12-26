//! Source Sight (decisions D332 and D333): an element's file and line in the app's code, read only when asked.

use std::path::Path;

use phonedriver_core::sight::{self, Unplaced};

use super::*;

/// How long a source read may take before the snapshot comes back without it. A debug app stopped at a breakpoint
/// never answers its VM service.
const SIGHT_LIMIT: Duration = Duration::from_secs(5);

/// When a source read's limit began.
pub(super) struct Before {
    began: Instant,
}

fn why(e: &Error) -> String {
    match e {
        Error::Refused { detail } => detail.clone(),
        Error::Unsupported { reason, .. } => (*reason).to_string(),
        other => other.to_string(),
    }
}

fn front(rendered: &Rendered) -> Option<AppId> {
    rendered.header.app.as_ref().map(|a| AppId(a.id.clone()))
}

impl Actor {
    /// Starts a source read's limit.
    pub(super) fn before_read(&self) -> Before {
        Before {
            began: Instant::now(),
        }
    }

    /// The app's source read and what `work` makes of it, within `SIGHT_LIMIT` of `before.began` in all. `work` runs
    /// off the actor's thread, so a reply that is slow to match cannot hold the daemon, and it is given the deadline,
    /// so it stops there instead of keeping a core busy after the reply (decision D899).
    async fn sight_then<T: Send + 'static>(
        &self,
        rendered: &Rendered,
        before: Before,
        work: impl FnOnce(sight::Sight, std::time::Instant) -> Option<T> + Send + 'static,
    ) -> Result<T, String> {
        let app = front(rendered).ok_or("no app is in front")?;
        let until = before.began + SIGHT_LIMIT;
        let late = || {
            format!(
                "{} did not give its source lines within {} s",
                app.0,
                SIGHT_LIMIT.as_secs()
            )
        };
        let device = self.device().map_err(|e| why(&e))?;
        let job = async {
            let sight = device.sight(&app).await.map_err(|e| why(&e))?;
            let done = until.into_std();
            tokio::task::spawn_blocking(move || work(sight, done))
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(late)
        };
        tokio::time::timeout_at(until, job)
            .await
            .unwrap_or_else(|_| Err(late()))
    }

    /// A snapshot's text with each placed element's location and one closing line, or with one line saying why
    /// there are none.
    pub(super) async fn sourced(
        &self,
        rendered: &Rendered,
        text: String,
        folder: Option<&Path>,
        before: Before,
    ) -> (String, Option<sight::Sight>) {
        let (shown, on, from) = (
            text.clone(),
            rendered.clone(),
            folder.map(Path::to_path_buf),
        );
        let work = move |sight: sight::Sight, until| {
            let sight = sight.placed(from.as_deref());
            Some((
                sight::annotate(&shown, &on, &sight, from.as_deref(), until)?,
                sight,
            ))
        };
        match self.sight_then(rendered, before, work).await {
            Ok((text, sight)) => (text, Some(sight)),
            Err(why) => (format!("{text}\nsource: none: {why}"), None),
        }
    }

    pub(super) async fn made_where(
        &mut self,
        s: &mut Session,
        p: crate::wire::WhereParams,
    ) -> Result<Value, Error> {
        let before = self.before_read();
        let now = self.fresh(s).await?;
        let found = s.resolve_read(&p.target, &now)?;
        let e = found.element.ok_or_else(|| Error::Refused {
            detail: "`where` names an element: a point is not one; give its @ref or its text"
                .into(),
        })?;
        let line = found.line.unwrap_or_else(|| now.line(&e));
        let no = |why: String| Error::Refused {
            detail: format!("no source line for {line}: {why}"),
        };
        let (target, from) = (e.clone(), p.folder.clone());
        let work = move |sight: sight::Sight, _| {
            let sight = sight.placed(from.as_deref());
            Some((sight.spot(&target, from.as_deref()), sight.note))
        };
        let (spot, note) = self.sight_then(&now, before, work).await.map_err(|why| {
            let id =
                e.id.as_deref()
                    .map(|i| i.split_once(":id/").map_or(i, |(_, n)| n));
            match id.filter(|i| !i.is_empty()) {
                Some(id) => no(format!("{why}; search the project for its id `{id}`")),
                None => no(why),
            }
        })?;
        match spot {
            Ok(spot) => Ok(json!({"line": spot.line(), "element": line})),
            Err(Unplaced::NotMade) => Err(no(match &note {
                Some(note) => {
                    format!("no widget of the app's own code has its id or its text; {note}")
                }
                None => "no widget of the app's own code has its id or its text".into(),
            })),
            Err(Unplaced::Places(n)) => Err(no(format!(
                "the app's own widgets with its text were made in {n} places"
            ))),
        }
    }
}
