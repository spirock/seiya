//! Declarative descriptions only. A descriptor never grants execution.
use serde_json::{json, Value};

pub(crate) struct ToolCatalog(Vec<Value>);

impl ToolCatalog {
    pub(crate) fn new() -> Self {
        Self(Vec::new())
    }

    pub(crate) fn add(&mut self, descriptor: Value) -> Result<(), &'static str> {
        let name = descriptor["function"]["name"]
            .as_str()
            .filter(|name| {
                !name.is_empty()
                    && name.len() <= 64
                    && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            })
            .ok_or("invalid_tool_name")?;
        if self.0.iter().any(|entry| entry["function"]["name"] == name) {
            return Err("duplicate_tool_name");
        }
        if descriptor["type"] != "function"
            || descriptor["function"]["parameters"]["type"] != "object"
            || descriptor["function"]["parameters"]["additionalProperties"] != false
        {
            return Err("invalid_tool_schema");
        }
        self.0.push(descriptor);
        Ok(())
    }

    pub(crate) fn into_json(self) -> Value {
        json!(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_rejects_duplicate_and_unbounded_argument_shapes() {
        let descriptor = json!({"type":"function","function":{"name":"fixture_read",
            "parameters":{"type":"object","properties":{},"additionalProperties":false}}});
        let mut catalog = ToolCatalog::new();
        assert_eq!(catalog.add(descriptor.clone()), Ok(()));
        assert_eq!(catalog.add(descriptor), Err("duplicate_tool_name"));
        assert!(catalog
            .add(
                json!({"type":"function","function":{"name":"fixture_invalid",
            "parameters":{"type":"object"}}})
            )
            .is_err());
        assert_eq!(catalog.into_json().as_array().unwrap().len(), 1);
    }
}
