use crate::models::BaseItemKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Abfrage für `GET /Items`.
///
/// Es werden nur Felder angefordert, die die Oberfläche tatsächlich anzeigt,
/// damit die Antworten klein und schnell bleiben.
#[derive(Debug, Clone, Default)]
pub struct ItemsQuery {
    pub parent_id: Option<String>,
    pub include_item_types: Vec<BaseItemKind>,
    pub recursive: bool,
    pub sort_by: Vec<String>,
    pub sort_order: SortOrder,
    pub start_index: Option<u32>,
    pub limit: Option<u32>,
    pub search_term: Option<String>,
    pub fields: Vec<String>,
    /// Filter wie `IsUnplayed` oder `IsFavorite`.
    pub filters: Vec<String>,
    /// Nur Einträge mit diesen Personen.
    pub person_ids: Vec<String>,
    /// Nur Einträge mit einem dieser Genres.
    pub genres: Vec<String>,
    /// Nur Einträge aus diesen Jahren.
    pub years: Vec<i32>,
    /// Mindestbewertung (Community-Bewertung, 0–10).
    pub min_community_rating: Option<f64>,
    /// Nur Einträge mit diesen Bildarten, z. B. `Backdrop`.
    pub image_types: Vec<String>,
    /// Nur Einträge dieser Studios.
    pub studio_ids: Vec<String>,
}

impl ItemsQuery {
    /// Filme und Serien einer Bibliothek, alphabetisch sortiert.
    pub fn library(parent_id: impl Into<String>) -> Self {
        Self {
            parent_id: Some(parent_id.into()),
            include_item_types: vec![BaseItemKind::Movie, BaseItemKind::Series],
            recursive: true,
            sort_by: vec!["SortName".into()],
            fields: vec!["PrimaryImageAspectRatio".into()],
            ..Default::default()
        }
    }

    pub fn page(mut self, start_index: u32, limit: u32) -> Self {
        self.start_index = Some(start_index);
        self.limit = Some(limit);
        self
    }

    pub(crate) fn to_pairs(&self, user_id: &str) -> Vec<(&'static str, String)> {
        let mut q: Vec<(&'static str, String)> = vec![("userId", user_id.to_owned())];
        if let Some(p) = &self.parent_id {
            q.push(("parentId", p.clone()));
        }
        if !self.include_item_types.is_empty() {
            let types: Vec<_> = self.include_item_types.iter().map(|k| k.as_str()).collect();
            q.push(("includeItemTypes", types.join(",")));
        }
        if self.recursive {
            q.push(("recursive", "true".into()));
        }
        if !self.sort_by.is_empty() {
            q.push(("sortBy", self.sort_by.join(",")));
            let order = match self.sort_order {
                SortOrder::Ascending => "Ascending",
                SortOrder::Descending => "Descending",
            };
            q.push(("sortOrder", order.into()));
        }
        if let Some(s) = self.start_index {
            q.push(("startIndex", s.to_string()));
        }
        if let Some(l) = self.limit {
            q.push(("limit", l.to_string()));
        }
        if let Some(t) = &self.search_term {
            q.push(("searchTerm", t.clone()));
        }
        if !self.fields.is_empty() {
            q.push(("fields", self.fields.join(",")));
        }
        if !self.filters.is_empty() {
            q.push(("filters", self.filters.join(",")));
        }
        if !self.person_ids.is_empty() {
            q.push(("personIds", self.person_ids.join(",")));
        }
        if !self.genres.is_empty() {
            q.push(("genres", self.genres.join("|")));
        }
        if !self.years.is_empty() {
            let years: Vec<String> = self.years.iter().map(|y| y.to_string()).collect();
            q.push(("years", years.join(",")));
        }
        if !self.image_types.is_empty() {
            q.push(("imageTypes", self.image_types.join(",")));
        }
        if !self.studio_ids.is_empty() {
            q.push(("studioIds", self.studio_ids.join("|")));
        }
        if let Some(r) = self.min_community_rating {
            q.push(("minCommunityRating", r.to_string()));
        }
        q.push(("enableImageTypes", "Primary,Backdrop,Thumb".into()));
        q.push(("imageTypeLimit", "1".into()));
        q.push(("enableTotalRecordCount", "true".into()));
        q
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_query_pairs() {
        let q = ItemsQuery::library("lib1").page(0, 100);
        let pairs = q.to_pairs("u1");
        let get = |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("userId"), Some("u1"));
        assert_eq!(get("parentId"), Some("lib1"));
        assert_eq!(get("includeItemTypes"), Some("Movie,Series"));
        assert_eq!(get("recursive"), Some("true"));
        assert_eq!(get("sortBy"), Some("SortName"));
        assert_eq!(get("limit"), Some("100"));
        assert_eq!(get("genres"), None);
    }

    #[test]
    fn filter_pairs() {
        let q = ItemsQuery {
            genres: vec!["Drama".into(), "Science Fiction".into()],
            years: vec![2020, 2021],
            min_community_rating: Some(7.0),
            ..ItemsQuery::library("lib1")
        };
        let pairs = q.to_pairs("u1");
        let get = |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("genres"), Some("Drama|Science Fiction"));
        assert_eq!(get("years"), Some("2020,2021"));
        assert_eq!(get("minCommunityRating"), Some("7"));
    }
}
