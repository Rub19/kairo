# Garder l'interface sur le compte VALORANT choisi

Demandé par Rub19 le 29 décembre 2026, sur la 0.7.6. Rien n'est encore codé.

## Ce que Rub19 voit

- Il a ajouté son compte Riot dans Kairo et joue en ce moment sur un autre compte.
- Kairo passe sur le compte ouvert dans le jeu, et les données de l'autre ne sont plus là.
- La liste des comptes ne se met à jour qu'après avoir relancé Kairo.

## Ce qu'il veut

- Choisir un compte dans le menu en bas à gauche et y rester, même si le jeu est ouvert sur un autre compte et même après avoir relancé Kairo.
- Retrouver tout de suite les données de ce compte : profil, parties, boutique, collection, missions, passe, objectifs, viseurs.
- Voir un compte dans la liste dès qu'il est ajouté ou vu dans le jeu, sans relancer.

## Ce que montre le code (lu, pas reproduit)

- `src/riot_web.rs` : `CHOSEN` (compte choisi) et `HERE` (compte vu dans le jeu) sont seulement en mémoire. Ils sont perdus à la fermeture de Kairo.
- `riot_web::settle` annule le choix dès qu'une partie est en cours, ou quand le compte du jeu change. `page_valo.rs`, vers la ligne 169, remet alors `a.vself` sur le compte du jeu.
- `riot_web::pick` ne retient le choix que pour un compte ajouté avec la connexion Riot. Un compte seulement vu dans le jeu redevient « aucun choix ».
- `comptes.rs::action` et la boucle de `page_valo.rs` vident `a.compte` à chaque changement. Boutique, missions et passe doivent donc être relus sur le réseau.
- `GOAL` et `NIGHT`, dans `valo_compte.rs` : vérifier s'ils sont bien séparés par compte. `GOAL` semble commun à tous les comptes.

## Proposition

1. Séparer deux idées : le compte **affiché** (choisi par Rub19) et le compte **du jeu**.
2. Enregistrer le compte affiché et les comptes vus dans le jeu avec `store`. Aucun jeton ni cookie dans ce fichier : seulement puuid, pseudo, tag et région.
3. Ne plus annuler le choix quand le compte du jeu change. Prévoir une ligne « Suivre le jeu » dans le menu pour revenir au mode automatique.
4. « Partie en direct », « Groupe » et les overlays suivent toujours le compte du jeu. Les autres pages suivent le compte affiché. Une petite mention dit quel compte est dans le jeu quand ce n'est pas le même.
5. Garder sur le PC la dernière réponse de chaque page, rangée par puuid, et l'afficher tout de suite avec sa date pendant la mise à jour.
6. Si la connexion Riot du compte affiché a expiré : montrer les données gardées et le bouton « Se connecter avec Riot », sans changer de compte.
7. Redessiner la liste des comptes juste après un ajout.

## Attention

- Ne jamais envoyer une demande d'un compte avec la session d'un autre. `net.rs`, vers les lignes 316 et 338, choisit la session avec `riot_web::chosen()`.
- Les actions qui écrivent (équipement, viseur, groupe, lancer une partie) doivent viser le bon compte, ou être cachées quand le compte affiché n'est pas celui du jeu.
- Les pseudos masqués des inconnus restent masqués.
- Pas de commentaire dans le code. Textes en français et en anglais.

## Fini quand

- [ ] Le jeu est ouvert sur le compte B, Rub19 choisit A : tout reste sur A pendant 10 minutes, pendant une partie et après avoir relancé Kairo.
- [ ] « Partie en direct » montre bien la partie de B.
- [ ] Jeu fermé : passer de A à B montre tout de suite les dernières données gardées de chacun.
- [ ] Un compte ajouté apparaît sans relancer Kairo.
- [ ] `e2e/comptes.txt` couvre ces cas, un test interne vérifie le choix gardé, et tous les essais passent.
