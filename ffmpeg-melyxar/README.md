# ffmpeg-melyxar

Le FFmpeg que Melyxar fait tourner : la dernière version stable officielle de FFmpeg, avec nos propres corrections. Ce dossier ne contient pas FFmpeg, seulement ce qui le distingue de l'officiel.

| Fichier | Rôle |
|---|---|
| `release` | La version officielle de départ, l'empreinte SHA-256 de son archive, et notre numéro de révision. |
| `patches/` | Nos corrections, appliquées dans l'ordre de leur numéro. Chacune commence par ce qu'elle corrige et pourquoi. |
| `configure-options` | Les options de compilation : seulement ce dont Melyxar se sert. |
| `packages` | Les paquets Debian nécessaires à la compilation, un par bibliothèque activée. |
| `build.sh` | Compile libplacebo à la version de `release`, puis télécharge l'archive de FFmpeg, vérifie son empreinte, applique les corrections et compile `ffmpeg` et `ffprobe`. |

Le script d'installation et de mise à jour lance `build.sh` et pose le résultat dans `/opt/melyxar/ffmpeg` (`bin` pour les outils, `lib` pour libplacebo, que les outils trouvent à côté d'eux). Il ne recompile que si quelque chose a changé dans ce dossier. C'est le seul FFmpeg que le serveur fait tourner : il n'en cherche aucun autre (voir le README des décisions).

## Les formats retirés

`configure-options` retire 52 décodeurs de formats qu'aucune médiathèque ne contient : MagicYUV (format de montage, faille « PixelSmash », CVE-2026-8461), les formats d'enregistrement d'écran (dont Flash Screen Video, fuite de mémoire non corrigée par FFmpeg) et ceux des cinématiques de jeux des années 90. Un fichier piégé pour l'un d'eux est alors un fichier que FFmpeg refuse d'ouvrir, plus une faille qu'il exécute. Gardés exprès bien que rares : Bink et Smacker, Windows Media Screen, Infinity IMM4/IMM5.

Vérifié avant de le garder : à part ces 52 décodeurs, tout est identique à la version d'avant (encodeurs, conteneurs, filtres, accélération matérielle, formats d'image) ; un échantillon de 32 fichiers dans les formats courants (vidéo, son, sous-titres, photos) se décode à l'identique, image par image ; un fichier MagicYUV est refusé proprement ; la suite complète de Melyxar donne les mêmes résultats avec l'une et l'autre version.

## Ce que l'officiel ne sait pas faire du tout

Deux corrections ajoutent quelque chose au lieu de réparer :

- **`degrain_vulkan`** (0008) enlève le grain d'un film sur la carte, Intel, AMD ou NVIDIA. Il compare chaque image aux deux d'avant et aux deux d'après, remises en place en suivant le mouvement, et mesure le grain dans le film lui-même. Options : `strength` (1 enlève à peu près tout le grain), `quality` (`full`, ou `light`, une fois et demie à deux fois plus rapide) et `format` (`nv12` ou `p010`, pour sortir en dix bits un film qui en a huit). Ses programmes sont dans `libavfilter/vulkan/degrain_*.glsl`, compilés avec FFmpeg.
- **`drop_grain`** (0009), une option de `av1_metadata`, retire d'un film AV1 la consigne qui fait ajouter du grain par le lecteur, sans rien décoder.

Vérifié : fidélité mesurée sur des films propres à qui un grain connu a été ajouté, en SDR comme en HDR10 ; image identique à un arrondi près sur une carte Intel et une carte AMD ; mêmes images qu'un film soit lu par la carte ou par le processeur ; débuts dans le noir, coupures de scène, tailles impaires ; aucune infraction propre au filtre relevée par l’outil de validation de Vulkan. Pas vérifié : une carte NVIDIA, une puce graphique intégrée.

## Passer à une nouvelle version de FFmpeg

1. Dans `release` : la nouvelle version, l'empreinte SHA-256 de son `.tar.xz` publiée sur ffmpeg.org, et `MELYXAR_REVISION` augmenté de 1 (il ne redescend jamais : c'est le nombre total de modifications faites de notre côté). Pour libplacebo, la nouvelle étiquette et le commit qu'elle désigne.
2. Vérifier que chaque correction s'applique encore (`build.sh` s'arrête sinon). Une correction reprise dans l'officiel est supprimée ; une correction qui ne s'applique plus est refaite sur le nouveau code.
3. Vérifier que les bibliothèques demandées par `configure-options` existent encore dans Debian aux versions que FFmpeg exige.

## Ajouter une correction

Un nouveau fichier dans `patches/`, numéroté à la suite, au format `diff -u` appliqué depuis la racine des sources de FFmpeg (`patch -p1`), avec en tête l'explication de ce qu'il corrige. Puis `MELYXAR_REVISION` augmenté de 1, y compris pour une option de `configure-options` modifiée.

## Ce qui reste à corriger

Melyxar doit tout faire sur la carte, qu'elle soit Intel, AMD ou NVIDIA, et pas seulement sur le matériel du mainteneur. Ce que FFmpeg officiel empêche encore, relevé dans le code du serveur, du plus utile au plus lourd :

1. **`overlay_vulkan` écrivait des heures mille fois trop grandes** : corrigé (correction 0002), vérifié sur la carte AMD : un film HDR avec sous-titres en images se lit, couleurs justes.
2. **Le passage d'une image de Vulkan à l'encodeur VAAPI** faisait un aller-retour complet carte, processeur, carte : corrigé par trois corrections reprises de Jellyfin (0003 à 0005), et le serveur essaie maintenant de garder l'image sur la carte, en vérifiant ses couleurs. L'image verte venait d'ailleurs : Vulkan rend mal une image à deux couches, le serveur lui en demande désormais une seule. Sur la RX 6600, les films réécrits en HEVC sortaient en une bande de couleurs éparpillées au-dessus du noir : l'encodeur HEVC d'AMD travaille avec d'autres réglages que ceux annoncés dans ses en-têtes (correction 0006, reprise de Jellyfin). Ensuite, seules les images clés sortaient justes et celles d'entre elles en blocs, dans le navigateur comme sur la SHIELD : FFmpeg retirait du flux la description que l'encodeur écrit avant chaque image clé et ne gardait que celle d'en tête, inexacte chez AMD (correction 0007, même origine). Vérifié sur la RX 6600 : image juste et fluide, dans le navigateur comme sur la SHIELD.
3. **La redescente d'une image de Vulkan vers le processeur** était faite par le processeur lui-même sur une carte dont toute la mémoire lui est ouverte, comme une Intel Arc : deux secondes pour une image 4K. Corrigé (correction 0010) : la carte la recopie d'abord dans la mémoire ordinaire. Mesuré sur une Arc A380 avec le pilote libre de Debian, dont la conversion HDR passe par là : 48 images 4K en 2,3 secondes au lieu de 8 en 17, images identiques ; rien ne change sur une RX 6600.
4. **Aucune conversion HDR propre aux cartes NVIDIA** : elles passent par Vulkan, avec un aller-retour de l'image et parfois une lecture par le processeur, faute de pouvoir passer une image du lecteur NVIDIA à Vulkan. Jellyfin a son filtre `tonemap_cuda` (environ 2 700 lignes).

Ce qui ne relève pas de FFmpeg et qu'une correction ici ne changerait pas : les limites des pilotes (un pilote AMD sans `tonemap_vaapi`, une carte qui refuse une taille), celles des navigateurs (un sous-titre en images ne peut être qu'incrusté), et le réveil lent des cartes AMD.
