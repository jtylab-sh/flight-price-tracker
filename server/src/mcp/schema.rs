//! JSON Schemas for the tools' arguments, from the same descriptions the
//! OpenAPI document is made of.

use rmcp::model::JsonObject;
use serde_json::Value;
use utoipa::ToSchema;

const REFERENCE: &str = "#/components/schemas/";

/// The schema of `T` on its own: the types it refers to are written out in
/// place, since there is no OpenAPI document around it.
pub fn of<T: ToSchema>() -> JsonObject {
    let mut named = Vec::new();
    T::schemas(&mut named);
    let named = named
        .into_iter()
        .map(|(name, schema)| (name, serde_json::json!(schema)))
        .collect();
    let mut schema = serde_json::json!(T::schema());
    write_out(&mut schema, &named);
    match schema {
        Value::Object(schema) => schema,
        _ => JsonObject::new(),
    }
}

fn write_out(schema: &mut Value, named: &JsonObject) {
    match schema {
        Value::Object(fields) => {
            let reference = fields.get("$ref").and_then(Value::as_str);
            let target = reference
                .and_then(|reference| reference.strip_prefix(REFERENCE))
                .and_then(|name| named.get(name)?.as_object().cloned());
            if let Some(target) = target {
                fields.remove("$ref");
                for (key, value) in target {
                    // What is said here about the field beats the type's own words.
                    fields.entry(key).or_insert(value);
                }
            }
            fields
                .values_mut()
                .for_each(|value| write_out(value, named));
        }
        Value::Array(items) => items.iter_mut().for_each(|item| write_out(item, named)),
        _ => {}
    }
}
