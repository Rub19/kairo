CREATE TABLE IF NOT EXISTS annonces (
  id TEXT PRIMARY KEY,
  cle TEXT NOT NULL,
  cree INTEGER NOT NULL,
  nom TEXT NOT NULL,
  tag TEXT NOT NULL,
  jeu TEXT NOT NULL,
  region TEXT NOT NULL,
  rang TEXT NOT NULL,
  role TEXT NOT NULL,
  cherche TEXT NOT NULL,
  but TEXT NOT NULL,
  micro INTEGER NOT NULL,
  langue TEXT NOT NULL,
  signale INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS annonces_liste ON annonces (jeu, region, cree);
CREATE INDEX IF NOT EXISTS annonces_cle ON annonces (cle);
CREATE TABLE IF NOT EXISTS signalements (
  annonce TEXT NOT NULL,
  par TEXT NOT NULL,
  cree INTEGER NOT NULL,
  PRIMARY KEY (annonce, par)
) WITHOUT ROWID;
