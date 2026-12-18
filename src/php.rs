use crate::{Error, Media, ModelKey, ModelRef, Repository, ResponsiveImage, Result};
use futures_util::future::BoxFuture;
use laravel::{
    db::{self, Builder, Values},
    model::{Column, CreateBuilder, Model, model},
    time::Timestamp,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, marker::PhantomData};

/// Map PHP v11's columns onto an application model, including native creating hooks.
/// Models must serialize their columns under the PHP column names.
pub trait PhpMediaModel: Model<Key = i64> + serde::Serialize {
    type OwnerKey: Clone + PartialEq + db::IntoExpr + db::Decode + Send + Sync + 'static;
    fn owner_key(key: &ModelKey) -> Result<Self::OwnerKey>;
    fn media_query() -> Builder<Self>;
    const MODEL_TYPE: Column<Self, String>;
    const MODEL_ID: Column<Self, Self::OwnerKey>;
    const UUID: Column<Self, Option<String>>;
    const COLLECTION: Column<Self, String>;
    const NAME: Column<Self, String>;
    const FILE_NAME: Column<Self, String>;
    const MIME_TYPE: Column<Self, Option<String>>;
    const DISK: Column<Self, String>;
    const CONVERSIONS_DISK: Column<Self, Option<String>>;
    const SIZE: Column<Self, i64>;
    const MANIPULATIONS: Column<Self, Value>;
    const CUSTOM_PROPERTIES: Column<Self, Value>;
    const GENERATED_CONVERSIONS: Column<Self, Value>;
    const RESPONSIVE_IMAGES: Column<Self, Value>;
    const ORDER: Column<Self, Option<i64>>;
    const CREATED_AT: Column<Self, Option<Timestamp>>;
    const UPDATED_AT: Column<Self, Option<Timestamp>>;
}

macro_rules! php_model {
    ($name:ident, $key:ty, $variant:ident) => {
        #[model(table = "media")]
        pub struct $name {
            pub id: i64,
            pub model_type: String,
            pub model_id: $key,
            pub uuid: Option<String>,
            pub collection_name: String,
            pub name: String,
            pub file_name: String,
            pub mime_type: Option<String>,
            pub disk: String,
            pub conversions_disk: Option<String>,
            pub size: i64,
            pub manipulations: Value,
            pub custom_properties: Value,
            pub generated_conversions: Value,
            pub responsive_images: Value,
            pub order_column: Option<i64>,
            pub created_at: Option<Timestamp>,
            pub updated_at: Option<Timestamp>,
        }
        impl PhpMediaModel for $name {
            type OwnerKey = $key;
            fn owner_key(key: &ModelKey) -> Result<$key> {
                match key {
                    ModelKey::$variant(key) => Ok(key.clone()),
                    _ => Err(Error::Invalid(
                        "owner key does not match the media model's model_id column".into(),
                    )),
                }
            }
            fn media_query() -> Builder<Self> {
                Self::query()
            }
            const MODEL_TYPE: Column<Self, String> = Self::model_type;
            const MODEL_ID: Column<Self, $key> = Self::model_id;
            const UUID: Column<Self, Option<String>> = Self::uuid;
            const COLLECTION: Column<Self, String> = Self::collection_name;
            const NAME: Column<Self, String> = Self::name;
            const FILE_NAME: Column<Self, String> = Self::file_name;
            const MIME_TYPE: Column<Self, Option<String>> = Self::mime_type;
            const DISK: Column<Self, String> = Self::disk;
            const CONVERSIONS_DISK: Column<Self, Option<String>> = Self::conversions_disk;
            const SIZE: Column<Self, i64> = Self::size;
            const MANIPULATIONS: Column<Self, Value> = Self::manipulations;
            const CUSTOM_PROPERTIES: Column<Self, Value> = Self::custom_properties;
            const GENERATED_CONVERSIONS: Column<Self, Value> = Self::generated_conversions;
            const RESPONSIVE_IMAGES: Column<Self, Value> = Self::responsive_images;
            const ORDER: Column<Self, Option<i64>> = Self::order_column;
            const CREATED_AT: Column<Self, Option<Timestamp>> = Self::created_at;
            const UPDATED_AT: Column<Self, Option<Timestamp>> = Self::updated_at;
        }
    };
}
php_model!(PhpMediaRecord, i64, Integer);
php_model!(PhpStringMediaRecord, String, String);

pub(crate) struct PhpRepository<M> {
    pub model: PhantomData<M>,
}

#[derive(Deserialize)]
struct Row {
    id: i64,
    model_type: String,
    model_id: ModelKey,
    uuid: Option<uuid::Uuid>,
    collection_name: String,
    name: String,
    file_name: String,
    mime_type: Option<String>,
    disk: String,
    conversions_disk: Option<String>,
    size: u64,
    manipulations: Value,
    custom_properties: Value,
    generated_conversions: Value,
    responsive_images: Value,
    order_column: Option<i64>,
    created_at: Option<Timestamp>,
    updated_at: Option<Timestamp>,
    #[serde(flatten)]
    attributes: serde_json::Map<String, Value>,
}

fn php_array(value: Value) -> Value {
    match value {
        Value::Object(map) if map.is_empty() => json!([]),
        value => value,
    }
}

fn php_object(value: Value) -> Value {
    match value {
        Value::Array(items) if items.is_empty() => json!({}),
        value => value,
    }
}

fn timestamp(seconds: u64) -> Result<Timestamp> {
    Timestamp::from_second(
        i64::try_from(seconds).map_err(|_| Error::Invalid("timestamp overflow".into()))?,
    )
    .map_err(|error| Error::Invalid(error.to_string()))
}

impl<M: PhpMediaModel> PhpRepository<M> {
    fn decode(&self, record: M) -> Result<Media> {
        let mut row: Row = serde_json::from_value(serde_json::to_value(record)?)?;
        for column in [
            &mut row.manipulations,
            &mut row.custom_properties,
            &mut row.generated_conversions,
            &mut row.responsive_images,
        ] {
            *column = php_object(std::mem::take(column));
        }
        let mut media = Media {
            id: row.id,
            revision: 0,
            uuid: row.uuid.unwrap_or_default(),
            owner: ModelRef::new(row.model_type, row.model_id),
            collection_name: row.collection_name,
            name: row.name,
            file_name: row.file_name,
            mime_type: row.mime_type.unwrap_or_default(),
            conversions_disk: row
                .conversions_disk
                .filter(|disk| !disk.is_empty())
                .unwrap_or_else(|| row.disk.clone()),
            disk: row.disk,
            size: row.size,
            order_column: row.order_column.unwrap_or_default(),
            custom_properties: row.custom_properties,
            manipulations: BTreeMap::new(),
            original_path: String::new(),
            generated_conversions: BTreeMap::new(),
            responsive_images: BTreeMap::new(),
            placeholders: BTreeMap::new(),
            created_at: row
                .created_at
                .map(|time| time.as_second().max(0) as u64)
                .unwrap_or_default(),
            updated_at: row
                .updated_at
                .map(|time| time.as_second().max(0) as u64)
                .unwrap_or_default(),
            attributes: row.attributes,
        };
        // Preserve PHP operations, including operations not supported by Rust's image processor.
        media
            .attributes
            .insert("_php_manipulations".into(), row.manipulations);
        media.attributes.insert(
            "_php_generated_conversions".into(),
            row.generated_conversions.clone(),
        );
        if let Some(generated) = row.generated_conversions.as_object() {
            for (name, done) in generated {
                if done != &Value::Bool(true) {
                    continue;
                }
                media
                    .generated_conversions
                    .insert(name.clone(), String::new());
            }
        }
        if let Some(responsive) = row.responsive_images.as_object() {
            for (name, images) in responsive {
                let key = if name == "media_library_original" {
                    ""
                } else {
                    name
                };
                let mut decoded = Vec::new();
                for file in images
                    .get("urls")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let file = file.as_str().ok_or_else(|| {
                        Error::Invalid("responsive URL must be a filename".into())
                    })?;
                    crate::storage::validate_file_name(file)?;
                    let dimensions = file
                        .rsplit_once("___")
                        .and_then(|(_, properties)| properties.split('.').next())
                        .and_then(|properties| properties.rsplit_once('_'))
                        .and_then(|(prefix, h)| prefix.rsplit_once('_').map(|(_, w)| (w, h)))
                        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                        .ok_or_else(|| {
                            Error::Invalid(format!("invalid PHP responsive filename: {file}"))
                        })?;
                    decoded.push(ResponsiveImage {
                        path: file.into(),
                        width: dimensions.0,
                        height: dimensions.1,
                    });
                }
                media.responsive_images.insert(key.into(), decoded);
                if let Some(svg) = images.get("base64svg").and_then(Value::as_str) {
                    media.placeholders.insert(key.into(), svg.into());
                }
            }
        }
        Ok(media)
    }

    fn responsive(media: &Media) -> Value {
        let mut result = serde_json::Map::new();
        for (name, images) in &media.responsive_images {
            let mut entry = json!({"urls": images.iter().map(|image| image.path.rsplit('/').next().unwrap_or(&image.path)).collect::<Vec<_>>()});
            if let Some(svg) = media.placeholders.get(name) {
                entry["base64svg"] = json!(svg);
            }
            result.insert(
                if name.is_empty() {
                    "media_library_original".into()
                } else {
                    name.clone()
                },
                entry,
            );
        }
        Value::Object(result)
    }

    fn generated(media: &Media) -> Value {
        let mut flags: serde_json::Map<_, _> = media
            .attributes
            .get("_php_generated_conversions")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(_, value)| **value == Value::Bool(false))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        flags.extend(
            media
                .generated_conversions
                .keys()
                .map(|name| (name.clone(), json!(true))),
        );
        Value::Object(flags)
    }

    fn manipulations(media: &Media) -> Result<Value> {
        let mut result = media
            .attributes
            .get("_php_manipulations")
            .cloned()
            .unwrap_or(json!({}));
        if !media.manipulations.is_empty() && !result.is_object() {
            result = json!({});
        }
        for (conversion, manipulations) in &media.manipulations {
            let mut operations = serde_json::Map::new();
            for manipulation in manipulations {
                let (name, args) = match manipulation {
                    crate::Manipulation::Width(width) => ("width", json!([width])),
                    crate::Manipulation::Height(height) => ("height", json!([height])),
                    crate::Manipulation::Grayscale => ("greyscale", json!([])),
                    crate::Manipulation::Blur(radius) => ("blur", json!([radius])),
                    crate::Manipulation::Brightness(value) => ("brightness", json!([value])),
                    crate::Manipulation::Contrast(value) => ("contrast", json!([value])),
                    crate::Manipulation::Gamma(value) => ("gamma", json!([value])),
                    crate::Manipulation::Rotate90 => ("rotate", json!([90])),
                    crate::Manipulation::Rotate180 => ("rotate", json!([180])),
                    crate::Manipulation::Rotate270 => ("rotate", json!([270])),
                    _ => return Err(Error::Invalid("this manipulation has no PHP-table encoding; use a conversion definition instead".into())),
                };
                if operations.insert(name.into(), args).is_some() {
                    return Err(Error::Invalid(
                        "PHP stores each manipulation name only once per conversion".into(),
                    ));
                }
            }
            result[conversion] = Value::Object(operations);
        }
        Ok(result)
    }
}

pub(crate) fn conversion_manipulations(
    media: &Media,
    name: &str,
) -> Result<Vec<crate::Manipulation>> {
    let Some(raw) = media.attributes.get("_php_manipulations") else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    let mut merged = serde_json::Map::new();
    for operations in [raw.get("*"), raw.get(name)].into_iter().flatten() {
        if operations == &json!([]) {
            continue;
        }
        let operations = operations
            .as_object()
            .ok_or_else(|| Error::Invalid("invalid PHP manipulation map".into()))?;
        for (operation, args) in operations {
            merged
                .entry(operation.clone())
                .or_insert_with(|| args.clone());
        }
    }
    for (operation, args) in &merged {
        let first = || {
            args.get(0)
                .cloned()
                .ok_or_else(|| Error::Invalid(format!("missing argument for {operation}")))
        };
        let manipulation = match operation.as_str() {
            "width" => crate::Manipulation::Width(serde_json::from_value(first()?)?),
            "height" => crate::Manipulation::Height(serde_json::from_value(first()?)?),
            "greyscale" => crate::Manipulation::Grayscale,
            "blur" => crate::Manipulation::Blur(serde_json::from_value(first()?)?),
            "brightness" => crate::Manipulation::Brightness(serde_json::from_value(first()?)?),
            "contrast" => crate::Manipulation::Contrast(serde_json::from_value(first()?)?),
            "gamma" => crate::Manipulation::Gamma(serde_json::from_value(first()?)?),
            "rotate" => match first()?.as_i64() {
                Some(90) => crate::Manipulation::Rotate90,
                Some(180) => crate::Manipulation::Rotate180,
                Some(270) => crate::Manipulation::Rotate270,
                _ => {
                    return Err(Error::Invalid(
                        "only quarter-turn PHP rotations are supported".into(),
                    ));
                }
            },
            _ => {
                return Err(Error::Invalid(format!(
                    "PHP manipulation {operation} cannot be regenerated by this processor"
                )));
            }
        };
        result.push(manipulation);
    }
    Ok(result)
}

impl<M: PhpMediaModel> Repository for PhpRepository<M> {
    fn uses_php_paths(&self) -> bool {
        true
    }
    fn find(&self, id: i64) -> BoxFuture<'_, Result<Option<Media>>> {
        Box::pin(async move {
            M::media_query()
                .find(id)
                .await?
                .map(|row| self.decode(row))
                .transpose()
        })
    }
    fn find_for_update(&self, id: i64) -> BoxFuture<'_, Result<Option<Media>>> {
        Box::pin(async move {
            M::media_query()
                .filter(M::META.key.eq(id))
                .lock_for_update()
                .first()
                .await?
                .map(|row| self.decode(row))
                .transpose()
        })
    }
    fn get<'a>(
        &'a self,
        owner: &'a ModelRef,
        collection: &'a str,
    ) -> BoxFuture<'a, Result<Vec<Media>>> {
        Box::pin(async move {
            let query = M::media_query()
                .filter(M::MODEL_TYPE.eq(&owner.kind))
                .filter(db::col(M::MODEL_ID.name()).eq(M::owner_key(&owner.id)?));
            let query = if collection == "*" {
                query
            } else {
                query.filter(M::COLLECTION.eq(collection))
            };
            query
                .get()
                .await?
                .into_iter()
                .map(|row| self.decode(row))
                .collect()
        })
    }
    fn get_many<'a>(
        &'a self,
        owners: &'a [ModelRef],
        collection: &'a str,
    ) -> BoxFuture<'a, Result<Vec<Media>>> {
        Box::pin(async move {
            let mut media = Vec::new();
            for (kind, keys) in
                crate::repository::keys_by_kind(owners, |owner| M::owner_key(&owner.id))?
            {
                let query = M::media_query()
                    .filter(M::MODEL_TYPE.eq(kind))
                    .filter(db::col(M::MODEL_ID.name()).is_in(keys));
                let query = if collection == "*" {
                    query
                } else {
                    query.filter(M::COLLECTION.eq(collection))
                };
                for row in query.get().await? {
                    media.push(self.decode(row)?);
                }
            }
            Ok(media)
        })
    }
    fn page(&self, after: i64) -> BoxFuture<'_, Result<Vec<Media>>> {
        Box::pin(async move {
            M::media_query()
                .filter(M::META.key.gt(after))
                .order_by(M::META.key.asc())
                .limit(128)
                .get()
                .await?
                .into_iter()
                .map(|row| self.decode(row))
                .collect()
        })
    }
    fn insert<'a>(&'a self, media: &'a Media) -> BoxFuture<'a, Result<i64>> {
        Box::pin(async move {
            let create: CreateBuilder<M> = M::media_query().create().into();
            let row = create
                .set(M::MODEL_TYPE, media.owner.kind.clone())
                .set(M::MODEL_ID, M::owner_key(&media.owner.id)?)
                .set(M::UUID, Some(media.uuid.to_string()))
                .set(M::COLLECTION, media.collection_name.clone())
                .set(M::NAME, media.name.clone())
                .set(M::FILE_NAME, media.file_name.clone())
                .set(M::MIME_TYPE, Some(media.mime_type.clone()))
                .set(M::DISK, media.disk.clone())
                .set(M::CONVERSIONS_DISK, Some(media.conversions_disk.clone()))
                .set(
                    M::SIZE,
                    i64::try_from(media.size)
                        .map_err(|_| Error::Invalid("size overflow".into()))?,
                )
                .set(M::MANIPULATIONS, php_array(Self::manipulations(media)?))
                .set(
                    M::CUSTOM_PROPERTIES,
                    php_array(media.custom_properties.clone()),
                )
                .set(M::GENERATED_CONVERSIONS, php_array(Self::generated(media)))
                .set(M::RESPONSIVE_IMAGES, php_array(Self::responsive(media)))
                .set(M::ORDER, Some(media.order_column))
                .set(M::CREATED_AT, Some(timestamp(media.created_at)?))
                .set(M::UPDATED_AT, Some(timestamp(media.updated_at)?))
                .await?;
            Ok(*M::META.key.get(&row))
        })
    }
    fn update<'a>(&'a self, media: &'a Media, _revision: i64) -> BoxFuture<'a, Result<u64>> {
        Box::pin(async move {
            // No revision column or invented lock token: PHP also uses last-write-wins. Writers
            // that must keep concurrent changes read the row with `find_for_update` first.
            let updated = M::media_query()
                .filter(M::META.key.eq(media.id))
                .update_values(
                    Values::new()
                        .set(M::NAME.name(), media.name.clone())
                        .set(M::FILE_NAME.name(), media.file_name.clone())
                        .set(
                            M::MANIPULATIONS.name(),
                            php_array(Self::manipulations(media)?),
                        )
                        .set(
                            M::CUSTOM_PROPERTIES.name(),
                            php_array(media.custom_properties.clone()),
                        )
                        .set(
                            M::GENERATED_CONVERSIONS.name(),
                            php_array(Self::generated(media)),
                        )
                        .set(
                            M::RESPONSIVE_IMAGES.name(),
                            php_array(Self::responsive(media)),
                        )
                        .set(M::ORDER.name(), media.order_column)
                        .set(M::UPDATED_AT.name(), timestamp(media.updated_at)?),
                )
                .await?;
            if updated == 0
                && M::media_query()
                    .filter(M::META.key.eq(media.id))
                    .exists()
                    .await?
            {
                return Ok(1);
            }
            Ok(updated)
        })
    }
    fn delete(&self, id: i64) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            M::media_query().filter(M::META.key.eq(id)).delete().await?;
            Ok(())
        })
    }
}
