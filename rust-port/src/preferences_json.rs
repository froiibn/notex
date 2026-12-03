//! Preserve fields written by newer versions while replacing only typed options.
use serde_json::Value;
pub fn overlay(existing:&mut Value,known:Value){merge(existing,known,false);}
fn merge(existing:&mut Value,known:Value,dynamic_map:bool){
    match (existing,known){
        (Value::Object(existing),Value::Object(known))=>{
            // Language override keys are user data, so removing an override
            // must not resurrect its previous entry as an unknown field.
            if dynamic_map{existing.retain(|key,_|known.contains_key(key));}
            for(key,value)in known{let is_map=key=="indentation";if let Some(old)=existing.get_mut(&key){merge(old,value,is_map);}else{existing.insert(key,value);}}
        }
        (existing,known)=>*existing=known,
    }
}
#[cfg(test)]mod tests{use super::*;
#[test]fn future_root_and_nested_fields_survive_typed_option_edit(){let mut stored=serde_json::json!({"future":{"🙂":"保留"},"print":{"future_spacing":17,"header_font":"Arial"},"dark_colours":[1,2]});overlay(&mut stored,serde_json::json!({"print":{"header_font":"Consolas"},"dark_colours":[3,4]}));assert_eq!(stored,serde_json::json!({"future":{"🙂":"保留"},"print":{"future_spacing":17,"header_font":"Consolas"},"dark_colours":[3,4]}));}
#[test]fn removed_language_override_stays_removed_while_retained_override_preserves_future_fields(){let mut stored=serde_json::json!({"indentation":{"rust":{"width":4,"future":true},"removed":{"width":3}}});overlay(&mut stored,serde_json::json!({"indentation":{"rust":{"width":8}}}));assert_eq!(stored,serde_json::json!({"indentation":{"rust":{"width":8,"future":true}}}));}
#[test]fn normalizing_missing_defaults_is_idempotent_for_cancel_and_unchanged_accept(){let mut stored=serde_json::json!({"future":19});let defaults=serde_json::json!({"print":{"header_font":"Arial"},"indentation":{}});overlay(&mut stored,defaults.clone());let initial=stored.clone();overlay(&mut stored,defaults);assert_eq!(stored,initial);}
}
