//! The parts list's rows of the selection alone (docs/ui/parts-list.md#rows): what the list and
//! the drawings at scale (docs/io/printing.md#parts-at-scale) show when parts are selected.

use skraft_model::EntityPath;
use skraft_model::cutlist::Row;
use skraft_tools::Editor;

/// `rows` reduced to the occurrences selected, as OpenCutList's list of a selection; none when
/// the selection holds no part.
pub(crate) fn selected(editor: &Editor, rows: &[Row]) -> Option<Vec<Row>> {
    let chosen: Vec<Row> = rows
        .iter()
        .filter_map(|r| {
            let paths: Vec<EntityPath> = r.paths.iter().filter(|p| selected_path(editor, p)).cloned().collect();
            (!paths.is_empty()).then(|| Row { paths, ..r.clone() })
        })
        .collect();
    (!chosen.is_empty()).then_some(chosen)
}

/// Is the occurrence `p` (from the root) selected: picked at any depth, itself or a module
/// above it, or under an occurrence selected in the context edited?
fn selected_path(editor: &Editor, p: &EntityPath) -> bool {
    let context = editor.context();
    let (selection, deep) = (editor.selection(), editor.deep_selection());
    // The occurrence of the context's module a part is placed under: the next one of its
    // chain after the context's.
    let under = p.occurrences.starts_with(context).then(|| p.occurrences.get(context.len()).copied().unwrap_or(p.entity));
    deep.iter().any(|d| leads_to(d, p)) || under.is_some_and(|id| selection.contains(&id))
}

/// Does the path `d` lead to `p`: `p` itself, or a module above it (a level of its path
/// picked in the tree drop-up)?
pub(crate) fn leads_to(d: &EntityPath, p: &EntityPath) -> bool {
    let chain = |e: &EntityPath| e.occurrences.iter().copied().chain([e.entity]).collect::<Vec<_>>();
    chain(p).starts_with(&chain(d))
}

#[cfg(test)]
mod tests {
    use skraft_model::Id;

    use super::*;

    #[test]
    fn a_part_is_selected_by_its_path_or_a_module_above_it() {
        let part = EntityPath::new(vec![Id(1), Id(2)], Id(3));
        assert!(leads_to(&part, &part));
        assert!(leads_to(&EntityPath::new(vec![Id(1)], Id(2)), &part), "its module, from the drop-up");
        assert!(leads_to(&EntityPath::root(Id(1)), &part), "the module at the top");
        assert!(!leads_to(&EntityPath::new(vec![Id(1)], Id(4)), &part), "another branch");
        assert!(!leads_to(&EntityPath::new(vec![Id(1), Id(2), Id(3)], Id(5)), &part), "below it");
    }
}
