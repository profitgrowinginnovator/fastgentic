fn viewer(ctx: &Context) -> Value {
    let documents: std::collections::BTreeSet<_> = ctx.scopes.iter().filter(|g| g.starts_with("document:")).collect();
    json!({"actor":ctx.actor,"tenant":ctx.tenant,"documents":documents})
}
