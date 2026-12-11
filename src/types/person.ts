export interface Person {
  id: number;
  name: string;
  face_count: number;
  representative_crop: string | null;
  encoded: string | null;
  representative_face_id: number | null;
}

export interface UnnamedFace {
  face_id: number;
  person_id: number | null;
  person_name: string | null;
  crop_path: string;
  encoded: string | null;
  photo_id: number;
}

export interface PersonCooccurrence {
  person_id: string;
  person_name: string | null;
  representative_crop: string | null;
  representative_encoded: string | null;
  photo_count: number;
  face_count: number;
}

export interface PersonPhoto {
  location: string;
  encoded: string | null;
  created: string;
  face_id: number;
}

export interface FaceCluster {
  person_id: number;
  faces: UnnamedFace[];
}

/**
 * One person-based live share (issue #17, paid tier): every photo of
 * `person_id` is auto-pushed to `recipient_device_id` while the share is
 * active. Mirrors `PersonShare` in `crates/siegu-core/src/database.rs`.
 */
export interface PersonShare {
  id: number;
  person_id: string;
  person_name: string | null;
  recipient_device_id: string;
  recipient_name: string | null;
  active: boolean;
  created_at: string;
  /** Photos queued for this share, waiting for the recipient to connect. */
  pending_count: number;
}

export interface AssignNameRequest {
  face_id: number;
  name: string;
}

export interface MergePeopleRequest {
  source_ids: number[];
  target_id: number;
}

/** A suggested name match for an unnamed face group, from embedding similarity. */
export interface FaceNameSuggestion {
  unnamed_person_id: string;
  suggested_person_id: string;
  suggested_person_name: string;
  similarity: number;
  face_count: number;
  representative_crop: string | null;
  representative_encoded: string | null;
  /** A real face id from the unnamed group, used to apply the suggested name. */
  representative_face_id: string | null;
}

/** High-confidence suggestions already applied, plus the lower-confidence ones
 *  still worth asking the user about. */
export interface NameSuggestionReview {
  applied: number;
  suggestions: FaceNameSuggestion[];
}
