pub mod calcul;
pub mod llm;
pub mod neurones;

pub const MODULES: &[(&str, &str, &[&str])] = &[
    (
        "calcul",
        include_str!("calcul.rs"),
        &["produit", "softmax", "argmax"],
    ),
    (
        "neurones",
        include_str!("neurones.rs"),
        &[
            "Reseau",
            "reseau",
            "apprendre",
            "classe",
            "probabilites",
            "entrainer_gpu",
        ],
    ),
    (
        "llm",
        include_str!("llm.rs"),
        &[
            "Modele",
            "lire_corpus",
            "modele_texte",
            "entrainer_texte",
            "generer_texte",
            "entrainer_texte_gpu",
        ],
    ),
];
