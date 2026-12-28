# Ecarts du fork Gaspezia/pumpkin par rapport a Pumpkin-MC/Pumpkin

Branche `gaspezia` = `upstream/master` + les lignes ci-dessous + ce dossier `gaspezia/` (CI, docs).
Mise a jour : `gaspezia/update.sh` (merge, jamais de rebase). Aucune PR ni message n'est poste sur Pumpkin-MC.
Depuis le 2026-12-22 : base `upstream/master` @ `95f537e27` (Minecraft 26.4.1), voir « Mise a jour du 2026-12-22 ».
Avant, depuis le 2026-12-07 (branche `gaspezia-next`, Gaspezia/Backlogs#293) : base `upstream/master` @ `3a28fa8db`, SDK invite v0.2 d'upstream ; voir « Mise a jour du 2026-12-07 » en fin de fichier.

## Patches

| # | Sujet | Commit(s) | PR / issue upstream | Statut | Date |
|---|-------|-----------|---------------------|--------|------|
| 1 | SDK invite du plugin API v0.2 (`plugin-v0_2`) | merge `1a5cff98f` (tete de PR `0740d3f6`), remis a jour le 2026-11-16 (tete `cc9102bd2`, qui retire `pumpkin-plugin-helpers` et retouche le SDK invite) | Pumpkin-MC/Pumpkin#3962 | remplace upstream par #4606 + #4609 ; abandonne le 2026-12-07 (2 lignes gardees, patchs 5 et 23) | 2026-11-10 |
| 2 | Confirmation de teleport : id perime ou inconnu ignore (plus de kick), kick seulement pour un doublon du dernier id sans attente (vanilla `handleAcceptTeleportPacket`) ; branche `gaspezia-patch/ignore-stale-teleport-id`, fichier `crates/pumpkin-core/src/net/java/play/confirm_teleport.rs`. Proposable upstream : oui (correctif autonome, test unitaire inclus) | PR Gaspezia/pumpkin #1 (merge `4558864a4`) | aucune (proposable) | abandonne le 2026-12-07 : couvert upstream (#3466) | 2026-11-11 |
| 3 | `player-spawn-location-event` tire aussi au join (reapplique a la main le 2026-11-16 : upstream a reorganise `spawn_java_player`, #3708) | branche `gaspezia-patch/spawn-location-on-join` | aucune (proposable) | PR Gaspezia/pumpkin #2 | 2026-11-11 |
| 4 | Metriques du processus pour les plugins v0.2 : `server.get-process-info` (temps CPU, CPU du cgroup, RSS, working set du cgroup, `memory.max`) et `world.get-loaded-chunk-count` (cette 2e fonction existe upstream depuis le 2026-11-16, meme signature : la version upstream est gardee) | branche `gaspezia-patch/process-metrics` | aucune (proposable) | PR Gaspezia/pumpkin #3 | 2026-11-12 |
| 5 | Feux d'artifice pour les plugins v0.2 : `world.spawn-firework` (fusee avec explosions colorees, explosion immediate optionnelle) | branche `gaspezia-patch/plugin-spawn-firework` | aucune (proposable) | PR Gaspezia/pumpkin #5 | 2026-11-16 |
| 6 | Dialogs utilisables depuis un plugin WASM v0.2 (serialiseur NBT, cles d'inputs, lecture du clic 26.2+) | branche `gaspezia-patch/plugin-dialog-nbt` | aucune (proposable) | PR Gaspezia/pumpkin #6 | 2026-11-16 |
| 7 | `Scoreboard::update_team` conserve les membres de l'equipe (la regle de collision serveur disparaissait apres le 1er `update_team`) | branche `gaspezia-patch/update-team-keeps-members` | aucune (proposable) | PR Gaspezia/pumpkin #7 | 2026-11-17 |
| 19 | Degats de la bordure du monde pour les joueurs hors zone de securite (formule vanilla `outside_border`) | branche `gaspezia-patch/world-border-damage` | aucune (proposable) | PR Gaspezia/pumpkin (lot 4 du 2026-11-20) | 2026-11-20 |
| 20 | `final-damage` et `health` dans `entity-damage-event` et `entity-damage-by-entity-event` | branche `gaspezia-patch/final-damage` | aucune (proposable) | PR Gaspezia/pumpkin (lot 4 du 2026-11-20) | 2026-11-20 |
| 21 | Laisse pour les plugins v0.2 (`set-leash-holder`, `get-leash-holder`, `get-leashed-entities`), forme de la PR upstream #3927 | branche `gaspezia-patch/entity-leash` | aucune (proposable) | PR Gaspezia/pumpkin (lot 4 du 2026-11-20) | 2026-11-20 |
| 22 | `entity-change-block-event` tire a l'atterrissage d'un bloc qui tombe | branche `gaspezia-patch/falling-block-change-event` | aucune (proposable) | abandonne le 2026-12-07 : couvert upstream | 2026-11-20 |
| 23 | `entity-explode-event` porte les blocs a detruire (reductibles) et le proprietaire | branche `gaspezia-patch/explosion-blocks` | aucune (proposable) | PR Gaspezia/pumpkin (lot 4 du 2026-11-20) | 2026-11-20 |
| 24 | `entity.get-owner` / `set-owner` et `world.spawn-primed-tnt` | branche `gaspezia-patch/entity-owner` | aucune (proposable) | PR Gaspezia/pumpkin (lot 4 du 2026-11-20) | 2026-11-20 |
| 25 | `player.launch-fireball` (puissance, incendiaire, vitesse) | branche `gaspezia-patch/launch-fireball` | aucune (proposable) | PR Gaspezia/pumpkin (lot 4 du 2026-11-20) | 2026-11-20 |
| 26 | `projectile-launch-event` pour tous les projectiles lances (perle, boule de neige, boule de feu...) | branche `gaspezia-patch/projectile-launch-all` | aucune (proposable) | PR Gaspezia/pumpkin (lot 4 du 2026-11-20) | 2026-11-20 |
| 27 | Combat PvP 1.8, lot 1 (activation) : `[pvp] combat = "legacy_1_8"` et `World::combat_mode()` ; aucun changement de comportement | branche `gaspezia-patch/pvp18-activation` | aucune (propre au fork) | PR Gaspezia/pumpkin (PvP 1.8, lot 1) | 2026-11-20 |
| 28 | Combat PvP 1.8, lot 1 (melee) : `Player::attack_legacy` (sans recharge ni balayage ni son d'attaque, table d'armes 1.8, Force/Faiblesse, Tranchant/Chatiment/Fleau, critique en sprint, animations 4 et 5, epuisement 0,3, jauge d'attaque masquee) et `entity/combat_legacy.rs` (fonctions pures testees contre les vecteurs) | branche `gaspezia-patch/pvp18-melee` | aucune (propre au fork) | PR Gaspezia/pumpkin (PvP 1.8, lot 1) | 2026-11-20 |
| 29 | Combat PvP 1.8, lot 1 (recul et sprint) : recul de base 1.8 (sans condition de sol, plafond 0,4, jet de resistance tout ou rien, direction depuis l'entite source), recul supplementaire (enchantement Recul + sprint) additif, arret du sprint serveur de l'attaquant, impulsion de saut du fantome serveur, borne +-3,9 du paquet | branche `gaspezia-patch/pvp18-knockback` | aucune (propre au fork) | PR Gaspezia/pumpkin (PvP 1.8, lot 1) | 2026-11-20 |
| 38 | Combat PvP 1.8, E3 : saut du fantome serveur un pas plus tard et seuil de remise a zero de la vitesse 0,005 (parite Paper en l'air) | branche `gaspezia-patch/pvp18-ghost-air` | aucune (propre au fork) | PR Gaspezia/pumpkin #40 | 2026-11-21 |
| 39 | `entity-explode-event` : `owner-id` pose meme si l'explosion ne touche aucun bloc (boule de feu avec `mobGriefing` coupe) | branche `gaspezia-patch/explosion-owner-id` | aucune (propre au fork) | PR Gaspezia/pumpkin #41 | 2026-11-21 |
| 40 | Combat PvP 1.8, L8 : faim et regeneration naturelle 1.8 | branche `gaspezia-patch/pvp18-hunger` | aucune (propre au fork) | PR Gaspezia/pumpkin #42 | 2026-11-21 |
| 41 | Combat PvP 1.8, L9 : degats et recul d'explosion 1.8 | branche `gaspezia-patch/pvp18-explosions` | aucune (propre au fork) | PR Gaspezia/pumpkin #43 | 2026-11-21 |
| 42 | Suivi des joueurs recalcule quand le mode de jeu de l'observateur change (spectateur qui ne voyait pas les autres spectateurs) | branche `gaspezia-patch/spectator-retrack` | aucune (proposable) | PR Gaspezia/pumpkin #44 | 2026-11-21 |
| 43 | Combat PvP 1.8, L9 : centre d'explosion de la TNT amorcee (milieu) et de la boule de feu (position avant le pas) | branche `gaspezia-patch/pvp18-tnt-center` | aucune (propre au fork) | PR Gaspezia/pumpkin #45 | 2026-11-21 |
| 44 | Combat PvP 1.8, L9 : rangee des pieds gardee dans l'exposition d'explosion | branche `gaspezia-patch/pvp18-exposure-floor` | aucune (propre au fork) | PR Gaspezia/pumpkin #46 | 2026-11-21 |
| 45 | `player.spawn-particles-data` : particules a donnees (dust, block, entity-effect...) envoyees a un seul joueur | branche `gaspezia-patch/player-particle-data` | aucune (proposable) | PR Gaspezia/pumpkin (lot 6 du 2026-11-22) | 2026-11-22 |
| 46 | `CHeadRot` (`entity_head_rotation`) envoye seulement pour les entites vivantes, a l'identique de vanilla (`Entity.getYHeadRot()` vaut 0 hors `LivingEntity`, octet inchange donc aucun paquet) ; un display ou toute entite non vivante n'en emet plus, joueurs, PNJ et mobs inchanges | branche `gaspezia-patch/head-rotation-living-only` | aucune (proposable) | PR Gaspezia/pumpkin | 2026-11-22 |
| 47 | Retrait d'un vehicule : l'ejection des passagers ne bloque plus sur `entity-dismount` (fin de l'interblocage du plugin) | branche `gaspezia-patch/vehicle-removal-dismount` | aucune (proposable) | PR Gaspezia/pumpkin (lot 6 du 2026-11-22) | 2026-11-22 |
| 48 | (commande retiree le 2026-12-22, le reste du patch est garde) Combat PvP 1.8 : commande `/combat [modern\|legacy_1_8]` (OP niveau 3) qui bascule le mode a chaud ; le mode vit dans un atomique du serveur (`Server::combat_mode()` / `set_combat_mode()`), initialise depuis `[pvp] combat`, non persiste ; les joueurs en ligne recoivent la jauge/vitesse d'attaque et l'inventaire renvoye (`Player::apply_combat_mode`) | branche `gaspezia-patch/pvp18-combat-toggle` | aucune (propre au fork) | PR Gaspezia/pumpkin #53 | 2026-11-22 |
| 49 | La bordure du monde se reduit aussi cote serveur : `Worldborder::diameter()` interpole entre l'ancienne taille et la cible sur la duree de `set-size-transition` (vanilla `MovingBorderExtent.getSize`) ; degats, `contains`, `clamp`, distance a la bordure l'utilisent ; `init-client` envoie la taille courante et le temps restant | branche `gaspezia-patch/border-lerp-server` | aucune (proposable) | PR Gaspezia/pumpkin (numero a recaler au merge groupe) | 2026-11-22 |
| 51 | Disparition des mobs a l'identique de vanilla 26.1 (`Mob.checkDespawn`) : decision pure `despawn_decision`, surcharges `removeWhenFarAway` / `requiresCustomPersistence` par type (villageois, marchand, golems, warden, axolotl, ocelot, nautile, piglin, raiders et patrouilleurs), retrait en Peaceful, plus `mob.set-remove-when-far-away` / `get-remove-when-far-away` (Bukkit `setRemoveWhenFarAway`) | branche `gaspezia-patch/mob-despawn-parity` | aucune (proposable) | PR Gaspezia/pumpkin | 2026-11-22 |
| 52 | Mannequin vanilla expose aux plugins WASM v0.2 : `mannequin.wit` (`mannequin-entity` : `from-entity`, `get-entity`, `get-profile`, `set-profile`, `set-layers`, `set-main-hand`, `set-immovable`, `set-description`) ; le codec `ProfileImpl` emet la forme statique complete de `ResolvableProfile` (uuid, nom, proprietes) quand `id` et `name` sont presents, et ecrit le modele du patch de skin en booleen (vanilla) | branche `gaspezia-patch/mannequin-wit` | aucune (proposable) | PR Gaspezia/pumpkin (numero a recaler) | 2026-11-23 |
| 53 | Degats d'explosion vanilla en combat moderne : `get_entity_damage_amount` multiplie par `7 * f` (`f = 2 * puissance`) au lieu de `7 * puissance` ; formule extraite (`vanilla_damage_amount`) et testee contre la formule Java (TNT 4, boule de feu 1, mouton SW 6) ; chemin 1.8 deja juste | branche `gaspezia-patch/explosion-damage-radius` | aucune (proposable) | abandonne le 2026-12-07 : couvert upstream (meme formule) | 2026-11-23 |
| 54 | abandonne le 2026-12-22 : couvert upstream (#4737) ; Une teleportation recentre la vue, les watchers et les tickets de chunks (`Player::request_teleport` appelle `chunker::update_position`), comme vanilla `ServerPlayer.teleportTo` -> `ChunkMap.move` : plus de chunks de l'ancienne zone retenus tant que le joueur reste immobile apres un `/tp` | branche `gaspezia-patch/teleport-recentre-chunks` | aucune (proposable) | PR Gaspezia/pumpkin (numero a recaler au merge groupe) | 2026-11-23 |
| 56 | abandonne le 2026-12-22 : couvert upstream (#3238) ; Eclairage des cartes chargees : au relight d'un chunk charge sans lumiere, les heightmaps sont recalculees depuis les blocs (`ProtoChunk::recompute_heightmaps_from_blocks`) au lieu de la valeur stockee, souvent perimee ; un conteneur de lumiere uniforme `Empty(v>0)` est envoye (>= 1.18) et sauvegarde (Anvil et pump) en section pleine (`LightContainer::light_bytes`), il n'est plus lu comme noir ; reprend l'idee de Pumpkin-MC#2612 (partie ciel). |
| 57 | abandonne le 2026-12-22 : couvert upstream (#3238) ; Eclairage des cartes chargees : au relight, le ciel repart de 0 (comme un chunk genere) et non de 15 ; sous un toit opaque, la descente de colonne s'arretait au premier bloc opaque et laissait le 15 de l'amorce dessous. |
| 58 | abandonne le 2026-12-22 : couvert upstream (#3238) ; Eclairage : la lumiere du ciel se propage a l'interieur des chunks voisins (propagation sur tout le cache, plus sur la seule fenetre 18x18) ; plus de gel des cellules deja reclamees par une graine (reprend Pumpkin-MC#2733). |
| 59 | Eclairage : la lumiere modifiee dans un chunk deja envoye (relight d'un voisin `Level`) est renvoyee aux joueurs qui le voient (`CLightUpdate`, chunk entier), comme `ChunkHolder.broadcastChanges` en vanilla ; depend du patch 58. |
| 60 | Plugins WASM : l'armure posee par `set_helmet`/`set_chestplate`/`set_leggings`/`set_boots`/`set_armor_contents` (hote v0.2) est diffusee aux joueurs qui voient le porteur (`CSetEquipment`), comme le tick vanilla `detectEquipmentUpdates`. |
| 61 | Un plugin qui annule `PlayerDropItemEvent` (touche Q / Ctrl+Q) remet l'objet en place cote client : `sync_hand_slot` de l'emplacement tenu, comme Paper. |
| 62 | Un objet jete depuis un menu ouvert (`THROW`, clic hors fenetre) declenche `PlayerDropItemEvent` ; si un plugin l'annule, la pile reste en place et la fenetre + le curseur sont resynchronises ; depend du patch 61. |
| 63 | Plugins WASM : `hide-entity` / `show-entity` par joueur (hote v0.2, Bukkit `Player.hideEntity`/`showEntity`) pour toute entite, pas seulement les joueurs ; la visibilite tient quand l'entite sort puis rentre de portee. |
| 64 | Jamais deux fois la creation d'un objectif de scoreboard ou d'une equipe vers un meme client : un `Add`/`Create` deja annonce devient `Update` (kick « Network Protocol Error », Gaspezia/Backlogs#220). |
| 65 | La vue d'un passager suit sa monture : la branche passager de `apply_client_move` appelle `chunker::update_position` a chaque paquet `Rot`, comme vanilla `handleMovePlayer` (`isPassenger()` -> `getChunkSource().move(player)`). Avant, un cavalier d'une monture deplacee par le serveur (mouton pousse par `set_velocity`, wagonnet) ne recevait plus les chunks suivants. Backlogs#296. |
| 66 | abandonne le 2026-12-22 : couvert upstream (#4921) ; Un joueur Java deconnecte est libere. Deux cycles `Arc` le gardaient en memoire : `Player -> client -> JavaClient.player -> Player` (casse en fin de `serve_java_connection` par `player.client.clear_player()`, et en fin du chemin Bedrock principal ; le sous-client Bedrock le faisait deja) et `Player -> screen_handler_sync_handler -> SyncHandler.player -> Player` (`SyncHandler` garde desormais un `Weak`). Avant, chaque connexion laissait environ 1 Mio en memoire (progres, inventaire, client) : le lobby Rust de staging finissait OOMKilled a 512 Mi. Gaspezia/Backlogs#327. |
| 67 | abandonne le 2026-12-22 : couvert upstream (#4906) ; Un clic gauche (paquet `Attack`, depuis 1.21.11) declenche `PlayerInteractEntityEvent` (action `Attack`, annulable) avant le traitement, comme le chemin `Interact(Attack)` des anciens clients ; l'evenement part avant l'interrupteur PvP, les spectateurs sont ignores en tete, et le traitement suit `event.action` et la cible revalidee apres les gestionnaires (alignement du 2026-12-11 sur la PR upstream Pumpkin-MC/Pumpkin#4906). Avant, un plugin ne voyait jamais un clic gauche sur une entite non vivante (`interaction` des hologrammes du Hall of Fame). Gaspezia/Backlogs#328. |
| 68 | Plugins WASM : `add-passenger` (hotes v0.1 et v0.2) monte de force, comme `Entity.addPassenger` de Bukkit (`startRiding(vehicle, true)`, qui saute `canRide` et `canAddPassenger`). Avant, un mob (un siege) refusait tout passager apres le premier, en silence : les montures 3D de gapi-rs (os en displays, puis cavalier, sur un mouton porteur) etaient partielles puis fermees depuis le rebase v0.2 du 07/12. Un refus restant (evenement de montee annule) est journalise en `warn`. Le clic droit d'un joueur garde le controle d'admission. Gaspezia/Backlogs#332. |
| 69 | abandonne le 2026-12-22 : couvert upstream (#4923) ; La bordure du monde arrive au client en TICKS et non en millisecondes : `Worldborder::lerp_ticks` (ms / 50, arrondi au-dessus) sert aux paquets `set_border_lerp_size` et `initialize_border` (temps restant du joueur qui arrive en cours de route). Le client 26.x decompte la transition par tick (`WorldBorder$MovingBorderExtent.update`), l'hote envoyait des millisecondes : une reduction de 30 s durait 25 min a l'ecran. Backlogs#337. |
| 70 | abandonne le 2026-12-22 : couvert upstream (#4926) ; Potion jetable et persistante : le son de bris part avec l'impact, evenement de niveau 1053 (`SoundSpellPotionSplash`) ou 1054 (`SoundInstantPotionSplash`, effet instantane) sauf fiole silencieuse, apres les particules 2002/2007 (vanilla `AbstractThrownPotion.onHit`). Backlogs#338. |
| 71 | `PlayerItemConsumeEvent` part a la FIN de la consommation (`LivingEntity.tick`, fin du decompte d'utilisation), plus au clic droit sur n'importe quel objet ; annule, rien n'est consomme (ni effet, ni objet) ; il porte `replacement` (reste de l'utilisation : fiole vide, bol... ; vide hors creatif sans reste), modifiable par le plugin (WIT v0.2 `player-item-consume-event.replacement: option<item-stack>`). Backlogs#333. |
| 72 | WIT v0.2 `server.get-combat-mode` / `server.set-combat-mode(combat-mode)` : bascule du mode de combat (`modern` / `legacy-1-8`) du serveur ENTIER a chaud (`Server::set_combat_mode`, comme `/combat`). Backlogs#323 et #336. |
| 73 | Changer d'emplacement (ou perdre l'objet de la main) pendant qu'on boit ou mange interrompt la consommation, comme `LivingEntity.updatingUsingItem` vanilla (`ItemStack.isSameItem`, sinon `stopUsingItem`) : ni evenement, ni effet, ni objet decremente. Avant : potion et pomme d'or infinies, une unite de l'objet du nouvel emplacement perdue. Backlogs#340. |
| 74 | abandonne le 2026-12-22 : couvert upstream (#4955) ; Changer d'emplacement pendant qu'on utilise la main principale arrete l'utilisation, quel que soit l'objet du nouvel emplacement (vanilla `handleSetCarriedItem` : `stopUsingItem()`) : potion vers une AUTRE potion ne continue plus de se boire. Complete le patch 73. Backlogs#344. |
| 75 | Un joueur qui repasse de spectateur a un autre mode SANS bouger reprend ses tickets de chunks (et recoit le chunk ou il se tient) : `Player::set_gamemode` rappelle `chunker::update_position` quand le statut spectateur change, et `update_position` ne sort plus tot si l'etat des tickets a tenir a change. Backlogs#345. |
| 77 | `HungerManager::tick` annonce chaque baisse de nourriture par `FoodLevelChangeEvent` (annulable, valeur modifiable ; modes moderne et 1.8) et l'epuisement de la regeneration par `EntityExhaustionEvent`, comme `FoodData.tick` de Paper (`callFoodLevelChangeEvent`, `causeFoodExhaustion`). Avant, un joueur blesse qui regenerait perdait de la nourriture sans aucun evenement : GArena, GSheepWars et GBedWars (qui annulent l'evenement) perdaient de la nourriture en Rust et pas en Java. Pas de changement WIT. Backlogs#348. |
| 78 | Un joueur en cours de `Player::teleport_world` reste trouvable : le serveur tient un registre des joueurs en transit (`Server::enter_transit`, garde RAII retiree a toute sortie) que consultent `get_player_by_uuid`, `get_player_by_name`, `get_all_players` et `get_player_count`, avec relecture si un transfert chevauche la lecture et sans doublon. Avant, entre le retrait de l'ancien monde et l'ajout au nouveau, le joueur n'etait dans aucune liste : les recherches des plugins echouaient sans message (lit d'attente Arena manquant). Meme code dans `upstream/master`. Pas de changement WIT. Backlogs#355. |
| 79 | Chaque monde cree apres le premier de sa dimension est annonce au client sous sa propre cle (`minecraft:<nom du dossier en minuscules>`, `_` pour les caracteres invalides, suffixe `_2`... en cas de collision, comme Paper) au lieu de `minecraft:overworld` : cle fixee une fois a l'entree du monde dans le serveur (`World::world_key`, `Server::assign_world_key`), portee par `PlayerSpawnData::with_world_name` (connexion, `CRespawn` de la reapparition et de `teleport_world`, liste des mondes de `CLogin`), par le point d'apparition du monde (`CPlayerSpawnPosition`), la derniere mort et la cible d'une pierre aimantee. Le type de dimension reste inchange, le monde par defaut et ses Nether/End gardent `minecraft:overworld`, `the_nether`, `the_end`. `Player::teleport_world` n'inscrit plus le joueur dans la liste du nouveau monde avant le `CRespawn` (un joueur ou une entite apparus avant lui etaient effaces par le client), et renvoie l'etat du tick. Avant, `void` et la carte d'un plugin portaient la meme cle : le client ne recreait pas son monde, et un chunk retire puis remis dans la meme image restait non charge en 26.2. Absent d'`upstream/master`. Pas de changement WIT. Backlogs#359. |
| 80 | La chute n'est plus annulee par un slime, une echelle, une toile ou de la neige poudreuse voisins : la regle de zone (3x3 sous l'entite) est retiree au profit de celle de vanilla 26.4 (bloc de `#minecraft:fall_damage_resetting` traverse par le trajet du joueur, ou contenant l'entite) | branche `gaspezia-patch/fall-damage-near-slime` | non propose | PR #91 | 2026-12-16 |
| 81 | Un bouclier leve bloque les coups au corps a corps de face (position de l'entite directe en repli), et l'apercu `final_damage` compte le blocage (bouclier, epee 1.8) ; explosion bloquee qui pousse, parade 1.8 d'un coup a 0, Resistance au feu dans l'apercu | branche `fix/shield-melee-source` | non (deja corrige en amont dans `5b4e8f242`) | PR #92, Gaspezia/Backlogs#367 #368 | 2026-12-17 |
| 82 | Une pose annulee (`PlayerInteractEvent`, `BlockCanBuildEvent`, `BlockPlaceEvent`) renvoie le bloc clique ET le voisin, comme vanilla (`JavaClient::resync_use_item_on`) | branche `fix/ack-pose-client-non-charge` | Pumpkin-MC#5095 (374b) | abandonne le 2026-12-22 : couvert upstream (#5095) ; PR #93, Gaspezia/Backlogs#374 | 2026-12-19 |
| 83 | Une entite retiree par un plugin n'est plus renvoyee (spawn) a un joueur apres son `CRemoveEntities` : drapeau `removed` du `TrackedEntity`, pose et relu sous le verrou d'ecriture de `seen_by` | branche `fix/tracker-spawn-apres-retrait` | non (deja corrige en amont par `9dccd4ad4`, Pumpkin-MC#4924 ; a retirer a la synchronisation, Backlogs#329) | abandonne le 2026-12-22 : couvert upstream (#4924) ; Gaspezia/Backlogs#373 | 2026-12-19 |
| 84 | Le piétinement de la terre labouree (`FarmlandBlock::on_landed_upon`) tire `EntityChangeBlockEvent` (nouveau bloc `minecraft:dirt`) avant de la remplacer ; un plugin qui l'annule la garde, la chute reste subie (parite Paper `FarmlandBlock.fallOn`) | branche `fix/pietinement-evenement` | aucune (proposable) | PR Gaspezia/pumpkin (Gaspezia/Backlogs#377) | 2026-12-19 |
| 85 | Un coup que le bouclier prend en entier ouvre quand meme la fenetre d'invulnerabilite (`hurt_cooldown` 20, `last_damage_taken` 0), comme vanilla `hurtServer` qui n'a pas de retour anticipe | branche `fix/shield-block-invulnerability` | aucune (proposable) | PR Gaspezia/pumpkin (Gaspezia/Backlogs#369) | 2026-12-20 |
| 86 | En combat `legacy_1_8` seulement, un coup de projectile a 0 degat (boule de neige, oeuf, perle, canne) touche de nouveau un joueur : recul et fenetre d'invulnerabilite, sans perte de vie. Tout autre coup a 0 reste refuse, comme Paper et l'amont | branche `fix/projectiles-explosions` | non (filtre present en amont) | Gaspezia/Backlogs#390 | 2026-12-21 |
| 87 | Tous les projectiles traversent une entite qui porte le tag `gaspezia.no_projectile` (vendeurs BedWars) | branche `fix/projectiles-explosions` | aucune (propre au fork) | Gaspezia/Backlogs#240 | 2026-12-21 |
| 88 | Le recul d'explosion d'un joueur Java voyage dans le champ `playerKnockback` du paquet d'explosion ; un joueur blesse recoit ensuite sa vitesse absolue en fin de tick, comme Paper | branche `fix/projectiles-explosions` | Pumpkin-MC#4739 (ouverte, approche reprise en plus court) | Gaspezia/Backlogs#242 | 2026-12-21 |
| 89 | En combat moderne, l'exposition d'une explosion compte la rangee des pieds (sol plat : 1 au lieu de 36/45) ; le 1.8 ne change pas | branche `fix/projectiles-explosions` | Pumpkin-MC#4739 (ouverte, corrige `clip.rs`, non repris) | Gaspezia/Backlogs#422 | 2026-12-22 |
| 90 | L'objet tenu par un joueur est annonce aux autres : a l'entree a portee, et a chaque changement (comparaison par tick des deux mains et de l'armure), comme vanilla `sendPairingData` et `detectEquipmentUpdates` | branche `gaspezia-patch/held-item-broadcast` | aucune (proposable) | PR Gaspezia/pumpkin (Gaspezia/Backlogs#424) | 2026-12-22 |
| 91 | En `legacy_1_8`, l'info-bulle des armes et outils affiche les degats 1.8 reellement appliques (modificateur d'attribut envoye au client seulement) ; hachages `attribute_modifiers`, `attack_range` et `consumable` conformes au client | branche `fix/infobulle-degats-1-8` | aucune (propre au fork ; les hachages sont proposables) | PR Gaspezia/pumpkin (Gaspezia/Backlogs#449) | 2026-12-24 |
| 93 | Une fin de minage est acceptee apres un abandon, si le bloc est le dernier commence (minage repris en sautant) | branche `fix/reprise-5323-5397-264` | Pumpkin-MC#5323 (fusionnee, reprise telle quelle ; le test est a nous) | Gaspezia/Backlogs#487 | 2026-12-25 |
| 94 | Le keep-alive ne coupe plus la lecture d'un paquet recu a moitie (deux boucles separees) | branche `fix/reprise-5323-5397-264` | Pumpkin-MC#5397 (fusionnee, reprise telle quelle) | Gaspezia/Backlogs#487 | 2026-12-25 |
| 95 | Le temps de minage repart de zero quand le joueur casse son bloc : un bloc repose au meme endroit ne se recasse pas d'un coup | branche `fix/reprise-5323-5397-264` | aucune (propre au fork, plus strict que vanilla) | Gaspezia/Backlogs#487 | 2026-12-26 |
| 96 | Les regles de jeu demandees par un plugin sont associees par leur nom, plus par leur position : en 26.4, `spawn_mobs = false` coupait `spawner_blocks_work` et les creatures apparaissaient | branche `fix/plugin-game-rule-order` | aucune (proposable, meme defaut dans `master` @ `42d29bf37`) | Gaspezia/Backlogs#491 | 2026-12-26 |
| 97 | Entite cachee par defaut : `world.spawn-hidden-entity-with-uuid`, montree joueur par joueur avec `player.show-entity` (Bukkit `setVisibleByDefault(false)`) | branche `feat/entite-cachee-par-defaut` | Pumpkin-MC#3734 (demande, ouverte) ; Pumpkin-MC#4894 (fermee sans fusion) | Gaspezia/Backlogs#493, pour #461 | 2026-12-26 |
| 37 | Combat PvP 1.8, lot 3 (L7, canne a peche) : lancer 1,5, gravite 0,04 puis trainee 0,92/0,5, accroche par un coup a 0 degat (recul et invulnerabilite), jamais de traction d'un joueur, flotteur retire si la canne n'est plus tenue | branche `gaspezia-patch/pvp18-rod` | aucune (propre au fork) | PR Gaspezia/pumpkin #39 | 2026-11-21 |
| 36 | Combat PvP 1.8, lot 3 (L6, projectiles) : depart a l'oeil avec decalage lateral 0,16, imprecision gaussienne 0,0075, ordre deplacement-trainee-gravite des objets lances, fleche dans l'eau, marge de collision 0,3, tireur touchable apres 5 ticks, Frappe sans resistance, potion jetable | branche `gaspezia-patch/pvp18-projectiles` | aucune (propre au fork) | PR Gaspezia/pumpkin #38 | 2026-11-21 |
| 18 | `hide-player` masque reellement le joueur cote client (destruction de l'entite, plus de spawn tant qu'il est cache, retrait de la tab list) ; `show-player` restaure | branche `gaspezia-patch/hide-player` | aucune (proposable) | PR Gaspezia/pumpkin (lot 3 du 2026-11-20) | 2026-11-20 |
| 17 | L'hote ne supprime plus une seconde fois les ressources `own` passees a l'invite (`handle-task`, `on-unload`, `handle-generate-phase`) : fin des traps `resource not present` | branche `gaspezia-patch/scheduler-no-double-delete` | aucune (proposable) | PR Gaspezia/pumpkin (lot 2 du 2026-11-20) | 2026-11-20 |
| 16 | `left-click-block` en ADVENTURE tire depuis l'animation du bras (parite Paper `handleAnimate`) | branche `gaspezia-patch/left-click-from-swing` | aucune (proposable) | PR Gaspezia/pumpkin (lot 2 du 2026-11-20) | 2026-11-20 |
| 15 | Pas de recul d'explosion quand les degats sont refuses (evenement annule par un plugin), parite Paper | branche `gaspezia-patch/explosion-knockback-cancelled` | aucune (proposable) | PR Gaspezia/pumpkin (lot 2 du 2026-11-20) | 2026-11-20 |
| 14 | Un spectateur ne peut pas attaquer (garde `may_attack` dans `Player::attack`, commune a Java, Bedrock et aux plugins) | branche `gaspezia-patch/spectator-no-attack` | aucune (proposable) | PR Gaspezia/pumpkin (lot 2 du 2026-11-20) | 2026-11-20 |
| 13 | `world.create-explosion` : le drapeau `create-fire` pose du feu dans le cratere (regle vanilla) | branche `gaspezia-patch/explosion-fire` | aucune (proposable) | PR Gaspezia/pumpkin (lot 2 du 2026-11-20) | 2026-11-20 |
| 12 | `entity.set-velocity` d'une entite non joueuse diffuse la vitesse aux clients (comme le `hurtMarked` de Paper) | branche `gaspezia-patch/entity-velocity-broadcast` | aucune (proposable) | PR Gaspezia/pumpkin (lot 2 du 2026-11-20) | 2026-11-20 |
| 8 | `play-sound`, `play-sound-at` et `stop-sound` de l'hote v0.2 : correspondance fiable entre le variant WIT et `pumpkin_data::sound::Sound` (plus de trap sur tout son) | branche `gaspezia-patch/plugin-play-sound` | aucune (proposable) | abandonne le 2026-12-07 : couvert upstream (#4160) | 2026-11-19 |
| 9 | `custom_name` d'un objet garde ses styles (gras, couleurs) a l'encodage reseau : `CustomNameImpl` encode comme `LoreImpl` | branche `gaspezia-patch/custom-name-styles` | aucune (proposable) | abandonne le 2026-12-07 : couvert upstream (#4687) | 2026-11-19 |
| 10 | `display.set-interpolation-start` toujours renvoye au client (champ force comme vanilla) : `SynchedEntityData::set_forced` | branche `gaspezia-patch/forced-interpolation` | aucune (proposable) | abandonne le 2026-12-22 : couvert upstream (#4889) ; PR Gaspezia/pumpkin (lot du 2026-11-19) | 2026-11-19 |
| 11 | Un trap de plugin journalise sa cause complete (chaine `Caused by`) : `DriverError` et log du scheduler en `Debug` | branche `gaspezia-patch/plugin-trap-cause` | aucune (proposable) | PR Gaspezia/pumpkin (lot du 2026-11-19) | 2026-11-19 |

### Patch 3 : `player-spawn-location-event` au join

- Quoi : `World::spawn_java_player` tire `PlayerSpawnLocationEvent` pour tout joueur Java (neuf ou connu) apres avoir calcule la position de depart (sauvegardee ou spawn du monde) et AVANT de l'appliquer, de charger le chunk central et d'envoyer `request_teleport`. La position renvoyee par le plugin est utilisee. Le respawn est inchange.
- Pourquoi : un joueur connu etait restaure a sa derniere position sans que le plugin puisse la changer (le plugin le teleportait ensuite : 2 paquets de position). Paper tire `AsyncPlayerSpawnLocationEvent` pour tous les joueurs avant l'apparition.
- Fichiers : `crates/pumpkin-core/src/world/mod.rs` (11 lignes dans `spawn_java_player`). WIT inchangee : le handler plugin doit etre `blocking = true` pour que l'hote relise `spawn-pos`.
- Limites : pas de monde, pas de rotation, pas de `is_new_player` dans l'evenement ; Bedrock non touche. Analyse : gaspezia-rs-plugins `docs/PARITE-PAPER-PUMPKIN.md` (G43, D12).
- Proposable upstream : oui (petit, sans dependance Gaspezia), a condition de l'ouvrir via l'utilisateur ; chevauche #4519 (`PlayerSpawnLocationEvent`, #4331) : relire cette PR d'abord.

### Patch 4 : metriques du processus pour les plugins

- Quoi : WIT v0.2, ajout seulement (les plugins compiles avant restent compatibles). `server.get-process-info() -> process-info` : `cpu-time-ms` (temps CPU utilisateur + systeme du processus, sysinfo), `available-cpus` (quota `cpu.max` cgroup v2 arrondi au-dessus, sinon `cpu.cfs_quota_us / cpu.cfs_period_us` v1, sinon CPU logiques), `memory-rss` (sysinfo), `memory-working-set` (working set du cgroup, comme kubelet et `kubectl top` : `memory.current` - `inactive_file` de `memory.stat` en v2, `memory.usage_in_bytes` - `total_inactive_file` en v1, `none` hors cgroup ; ajoute le 2026-11-19, le RSS comptait ~60 Mio de cache de fichier de plus), `memory-limit` (`memory.max` v2 ou `memory.limit_in_bytes` v1, `none` si illimite). Champs CPU soumis a `sys.info` ou `sys.info.cpu`, memoire a `sys.info` ou `sys.info.ram`, comme `get-sys-info`. `world.get-loaded-chunk-count() -> u32` (`Level::loaded_chunk_count`).
- Pourquoi : le `/gc` de GAPI (Java) affiche charge CPU du processus, memoire et chunks charges par monde ; un plugin WASM n'a ni `/proc` ni cgroup (aucun repertoire ouvert dans le contexte WASI) et `get-sys-info` ne donne que la machine entiere.
- Fichiers : `crates/pumpkin-plugin-wit/v0.2/server.wit` ; `crates/pumpkin-wasm-host-v0_2/src/server.rs` (lecture cgroup + tests). `world.get-loaded-chunk-count` est upstream depuis la mise a jour du 2026-11-16.
- Limites : la charge CPU se calcule cote plugin entre deux releves de `cpu-time-ms` ; lecture cgroup Linux seulement (ailleurs : CPU logiques, pas de limite).
- Proposable upstream : oui (sans dependance Gaspezia), a condition de l'ouvrir via l'utilisateur.

### Patch 5 : feux d'artifice pour les plugins

- Quoi : WIT v0.2, ajout seulement. `enum firework-shape` (small-ball, large-ball, star, creeper, burst = ids vanilla 0-4), `record firework-explosion` (`shape`, `colors`, `fade-colors` en RGB `u32`, `trail`, `twinkle`) et `world.spawn-firework(pos, flight-duration: u8, explosions, detonate) -> option<entity>`. L'hote construit la pile `firework_rocket` avec le composant `fireworks` (`build_fireworks` : explosions, couleurs et couleurs de fondu plafonnees a 256 comme le codec reseau), cree un `FireworkRocketEntity` et le fait apparaitre par `World::spawn_entity`. Si `detonate`, `explode_and_remove` est appele dans l'appel : les clients recoivent apparition, metadonnees, evenement d'entite 17 puis suppression.
- Pourquoi : le mode Java dessine des feux d'artifice colores (victoire, fins de manche) avec `FireworkMeta` ; un plugin WASM n'avait aucun moyen de creer une fusee ni d'en fixer les explosions.
- Fichiers : `crates/pumpkin-plugin-wit/v0.2/world.wit` ; `crates/pumpkin-wasm-host-v0_2/src/world.rs` (`spawn_firework`, `build_fireworks`, tests) et `bindings.rs` (fonction asynchrone) ; `crates/pumpkin-plugin-api-v0_2/src/lib.rs` (reexport des 2 types). Aucune modification du coeur.
- Limites : un `EntitySpawnEvent` annule fait renvoyer `none` (aucune fusee). Les couleurs sont stockees telles quelles (`u32 as i32`, pas de masque). Ecart Paper : `Firework.detonate()` explose au tick suivant (`setLife(lifetime + 1)`), ici l'explosion a lieu pendant l'appel ; le rendu client est identique. Le `FireworkExplodeEvent` peut annuler l'explosion (la fusee reste alors en vol).
- Degats : l'explosion inflige les degats vanilla (5 + 2 x nombre d'explosions, rayon 5 blocs ; Paper identique) : faire exploser loin des joueurs.
- Proposable upstream : oui (sans dependance Gaspezia), a condition de l'ouvrir via l'utilisateur.

### Patch 6 : Dialogs depuis un plugin WASM v0.2

- Quoi : `Dialog::to_nbt_compound(version)` ecrit a la main le format vanilla 26.3 (`Dialog.DIRECT_CODEC`) ; `DialogNBT::from_dialog` ne renvoie plus d'erreur pour un dialogue valide. Conventions imposees par l'hote (WIT inchangee) :
  - cles des inputs : `key = "i{index}"` (`i0`, `i1`... dans l'ordre de `inputs`) ;
  - ids des options de `single-option` : l'index decimal (`"0"`, `"1"`...) ; `initial-index` devient `initial: true` sur cette entree ;
  - `after-action` : le serialiseur n'ecrit que `close` ou `wait_for_response` ; toute autre valeur (`peek`, `pop`, `none`, inconnue) devient `close` ; absent : champ omis (defaut vanilla). Cela corrige aussi l'hote v0.1 (qui envoie `peek`/`pop`) sans le modifier ;
  - boutons repartis selon le type : `multi-action` -> `actions` (au moins un), `confirmation` -> `yes`/`no` (les deux premiers), `notice` -> `action` (le premier, optionnel), `server-links` -> champs communs seulement ;
  - `custom-click` -> `minecraft:dynamic/custom` avec `id` et `additions` (le payload s'il se decode en compound NBT sans nom, sinon omis) ; `open-url` -> `minecraft:open_url` ;
  - inputs : `number-range` -> `start`/`end`/`initial`/`step` ; `text` -> `initial` et `max_length` = max(32, longueur de `initial`) ; `boolean` -> `initial`.
  - Valeurs recues au clic (`dialog-click-action-event.payload` = arbre NBT sans nom, compound) : cle `i{index}` -> `Byte` (boolean, 0/1), `Float` (number-range), `String` (text, et id de l'option choisie). Les cles des inputs ecrasent celles d'`additions`.
  - Lecture du clic (config et play) : 26.2+ = VarInt de longueur (<= 65536) puis NBT, `00` = pas de payload ; avant 26.2 = bool + NBT (comportement precedent). Avant ce patch, un payload de 128 octets ou plus etait corrompu et l'absence de payload donnait `Some([0])`.
  - validation (le client leve une `DecoderException` et deconnecte le joueur sur tout champ invalide, donc un dialogue refusable est une erreur cote serveur, rien n'est envoye) : `width` d'un bouton dans 1..=1024 (`Dialog.WIDTH_CODEC`) ; `id` d'un `custom-click` = Identifier valide (parseur `pumpkin_util::identifier`) ; `single-option` sans option refuse ; `number-range` decroissant accepte, `initial` compare aux bornes reelles min/max ;
  - `send_packet` / `enqueue_client_packet` / `try_send_packet` journalisent l'erreur de serialisation au lieu de l'avaler : `warn!` une seule fois par type de paquet pour la duree du processus, puis `debug!` (la meme erreur reviendrait a chaque synchro, par joueur).
- Pourquoi : `from_dialog` renvoyait « Serializing Dialog struct to NBT is not supported » et l'erreur etait avalee : le joueur ne voyait rien. Format verifie contre le vrai codec Java 26.3 (test `#[ignore]` `write_nbt_for_java_verifier` + harnais Java hors depot).
- Fichiers : `crates/pumpkin-protocol/src/java/client/dialog.rs` ; `crates/pumpkin-protocol/src/java/server/{play,config}/custom_click_action.rs` ; `crates/pumpkin-wasm-host-v0_2/src/events/dialog.rs` ; `crates/pumpkin-core/src/net/java/mod.rs`.
- Limites : `dialog-list`, les corps `item` et les valeurs refusables ci-dessus sont refuses (erreur journalisee, rien affiche) ; `columns`, `exit_action`, `button_width`, `placeholder`, `label_visible`, `multiline` ne sont pas exprimables (WIT inchangee) ; les liens de `server-links` sont ignores (vanilla les prend du paquet server_links) ; `initial` hors des bornes et `step` <= 0 d'un `number-range` sont omis (le client les refuserait) ; le plugin doit valider lui-meme les valeurs recues (client modifiable).
- Proposable upstream : oui pour le serialiseur et la lecture du clic (correctifs autonomes) ; la convention des cles `i{index}` est propre au fork (upstream voudra sans doute `key` dans le WIT, changement cassant).

Base initiale : upstream `master` @ `eda69440e` (0.2.2+26.3-26.60).

### Patch 7 : `update_team` conserve les membres

- Quoi : `Scoreboard::update_team` remplacait l'equipe par celle construite par l'appelant (l'hote WASM la construit avec `players: []`) : la liste des membres cote serveur etait perdue. Elle est maintenant reprise de l'equipe existante avant le remplacement. Le paquet `CSetPlayerTeam` en mode `Update` n'est pas modifie : il ne porte que les options, sans membres, comme vanilla (`ClientboundSetPlayerTeamPacket.createPlayerPacket(team, false)`) ; le client garde donc les siens.
- Pourquoi : apres un `update_team`, `get_entity_team(nom)` renvoyait `None` et la regle de collision d'equipe du coeur (`is_allowed_by_team_rules`, `push_entities`) ne s'appliquait plus aux joueurs de l'equipe. Un mode qui met a jour l'equipe a chaque manche perdait la regle des la 1re.
- Fichiers : `crates/pumpkin-core/src/world/scoreboard.rs` (`update_team` + module `tests`, test `update_team_keeps_members_and_applies_options`, ecrit d'abord et rouge avant le correctif).
- Limites : un `update_team` ne peut plus vider les membres (il faut `clear_team_players` ou `remove_player_from_team`, comme vanilla). La copie WASM v0_1 passe par la meme methode du coeur : corrigee du meme coup.
- Proposable upstream : oui (sans dependance Gaspezia), a condition de l'ouvrir via l'utilisateur.

### Patch 8 : `play-sound` de l'hote v0.2

- Quoi : le nom interne etait construit par `format!("{sound:?}")` en minuscules (`Debug` d'un enum wasmtime donne `Sound::EntityGenericExplode`) et ne correspondait a aucun son : `Unknown sound`, erreur `wasmtime` et instance du plugin tuee. `from_wit_sound` (`wasm-host-v0_2/src/world.rs`) compare maintenant les deux noms sur leurs seuls caracteres alphanumeriques (`entity.generic.explode` et `EntityGenericExplode`), via une table construite une fois depuis `Sound::slice()`. Utilise par `World::play_sound`, `Player::play_sound`, `play_sound_at` et `stop_sound`. Un son sans correspondance est ignore avec un avertissement, sans trapper.
- Pourquoi : tout plugin qui appelait `play-sound` perdait son instance au premier appel (constate au banc Moutrun-rs, `entity.generic.explode`).
- Fichiers : `crates/pumpkin-wasm-host-v0_2/src/world.rs` (helper + tests : un son de chaque categorie, unicite des noms normalises), `player.rs`.
- Limites : la signature WIT est inchangee (`play-sound` ne renvoie pas de resultat) : un son inconnu est silencieux cote plugin.
- Proposable upstream : oui (a verifier d'abord si upstream l'a deja corrige), a condition de l'ouvrir via l'utilisateur.

### Patch 9 : `custom_name` style sur le reseau

- Quoi : `CustomNameImpl::serialize` aplatissait le composant en texte (`get_text()`) : le client recevait une chaine brute, sans gras ni couleur, et en italique par defaut. Il l'encode maintenant avec `encode_for_version(V_26_2)`, comme `LoreImpl`. Le hash (`basic.rs`) reste celui du texte, comme pour le lore.
- Pourquoi : les noms d'objets des modes (ex. le lit du lobby : `<bold><red>Retour au Spawn</red></bold> ...`) perdaient leurs styles.
- Fichiers : `crates/pumpkin-protocol/src/codec/data_component.rs` (+ test `custom_name_keeps_its_styles_on_the_wire` : un nom gras et rouge relu par `deserialize` garde ses styles).
- Limites : le defaut italique du client reste pour un nom sans `italic:false` explicite (a poser cote mode).
- Proposable upstream : oui (sans dependance Gaspezia), a condition de l'ouvrir via l'utilisateur.

### Patch 10 : interpolation d'un display toujours envoyee

- Quoi : `SynchedEntityData::set` ne marque un champ sale que si sa valeur change. `SynchedEntityData::set_forced` (et `Entity::set_synced_data_forced`) le marque toujours, comme le `force=true` de vanilla (`Display.setTransformationInterpolationDelay`). `DisplayEntity::set_interpolation_start_delta_ticks` l'utilise.
- Pourquoi : le client ne relance l'interpolation d'un display qu'a la reception de ce champ ; sans cela, une animation envoyee avec `delay=0` et `duration=n` saute d'une pose a l'autre au lieu d'etre lissee.
- Fichiers : `crates/pumpkin-core/src/entity/synched_entity_data.rs` (+ test `set_forced_marks_dirty_even_when_unchanged`), `entity/mod.rs`, `entity/decoration/display.rs`.
- Limites : le renvoi groupe de l'etat du display (`display.rs`, autre appel a `START_INTERPOLATION`) garde l'envoi sur changement.
- Proposable upstream : oui (fidelite vanilla).

### Patch 11 : cause complete d'un trap de plugin

- Quoi : `DriverError::new(error.to_string())` (`pumpkin-plugin-runtime/src/executor.rs`) devient `format!("{error:?}")`, et le log du scheduler (`pumpkin-wasm-host/src/scheduler.rs`) passe de `%error` a `error = ?error` : le `Debug` d'une erreur `wasmtime` garde la chaine `Caused by`.
- Pourquoi : un trap ne journalisait que `error while executing at wasm backtrace`, sans la cause, ce qui bloquait le diagnostic.
- Fichiers : les deux ci-dessus. Journalisation seule, aucun changement de comportement.
- Proposable upstream : oui.


### Patch 17 : plus de double suppression des ressources `own`

- Quoi : le scheduler (`pumpkin-wasm-host/src/scheduler.rs`, branches v0_1 et v0_2) refaisait `resource_table.delete::<Arc<Server>>(new_own(rep))` apres `handle_task`. Le handle est passe en `own` : l'invite le libere (l'hote le retire de la table via `drop`). Si l'invite creait une ressource entre-temps (entite de `spawn-entity`, flux wasi...), elle reprenait la case et ce second delete la DETRUISAIT ; l'appel suivant trappait (`resource not present`). Meme motif retire pour `on-unload` (contexte, `runtime.rs`) et `handle-generate-phase` (`ChunkBuffer`, hotes v0_1 et v0_2). Non touches : le dispatch d'evenements (il ne supprime que les ressources du RETOUR de l'invite, ou en cas d'echec avant l'appel) et les chemins d'erreur avant l'appel de `mob.rs`.
- Preuve (banc du moteur de modeles) : 4 traps sur 4 avec l'ancien code, 0 sur 3 sans la liberation.
- Fichiers : `crates/pumpkin-wasm-host/src/scheduler.rs`, `runtime.rs`, `crates/pumpkin-wasm-host-v0_1/src/world.rs`, `crates/pumpkin-wasm-host-v0_2/src/world.rs`.
- Limites : pas de test unitaire (il faudrait un composant invite compile pour reproduire la reutilisation de case) ; si l'invite trappe avant de liberer le handle, celui-ci reste dans la table (fuite negligeable, le store est mort).

### Patch 12 : `set-velocity` diffuse la vitesse

- Quoi : l'hote v0.2 (`entity.rs`, `set_velocity`) faisait `velocity.store(..)` seul : le client ne recevait la vitesse qu'au prochain envoi periodique, d'ou des arcs saccades (moutons lances, missiles, recul). Il appelle maintenant `Entity::set_velocity`, qui stocke puis envoie `CEntityVelocity` aux observateurs (ou `send_hurt_velocity` pour un joueur), comme l'hote joueur.
- Pourquoi : un mode qui pose une vitesse a chaque tick ou lance une entite en arc obtenait 0,7 a 4 paquets de vitesse par seconde au lieu d'un par tick.
- Fichiers : `crates/pumpkin-wasm-host-v0_2/src/entity.rs` ; test `set_velocity_is_sent_to_watchers` dans `crates/pumpkin-core/src/entity/mod.rs`.
- Limites : un envoi par appel (pas de regroupement par tick).
- Proposable upstream : oui.
- Suite (`gaspezia-patch/velocity-broadcast-parity`) : `Entity::set_velocity` n'ecrase plus `last_sent_velocity` (vanilla `lastSentMovement` : `hurtMarked` n'y touche pas, seul le bloc a intervalle de `ServerEntity.sendChanges` l'ecrit). Avant, un mode qui posait la vitesse a chaque tick recevait, tous les 3 ticks, un 2e paquet avec la vitesse apres frottement (0,18 puis 0,0983). Le diffuseur `send_velocity_to_watchers` (vehicules, minecarts, tracker) garde l'ecriture. Test : `set_velocity_keeps_last_sent_for_the_interval_check`.


### Patch 13 : feu d'explosion

- Quoi : l'hote v0.2 ignorait `create-fire` (`_create_fire`) et le cœur avait un `// TODO: fire`. `Explosion::with_fire` (+ `World::explode_with_fire`) pose, apres la destruction des blocs, du feu sur chaque position detruite avec 1 chance sur 3, si elle est de l'air au-dessus d'une face pleine (regle vanilla `ServerExplosion.interactWithBlocks`) ; feu d'ame sur sable/terre des ames, `FireBlock::get_state_for_position` sinon. Pas de feu sans destruction de blocs (`interaction::none`), comme vanilla.
- Pourquoi : les moutons incendiaires et les boules de feu d'un mode devaient poser le feu a la main (photo des blocs avant/apres).
- Fichiers : `crates/pumpkin-core/src/world/explosion.rs` (+ test `fire_is_scattered_on_one_in_three_air_positions_above_solid`), `world/mod.rs`, `crates/pumpkin-wasm-host-v0_2/src/world.rs`.
- Limites : les autres appelants (`explode`, `explode_from`) ne posent pas de feu (comportement inchange).
- Proposable upstream : oui.


### Patch 14 : un spectateur n'attaque pas

- Quoi : `Player::attack` (`pumpkin-core/src/entity/player.rs`) sort immediatement si le joueur est en `GameMode::Spectator`, comme le `handleAttack` vanilla. Placee dans `attack` plutot que dans `net/java/play/attack.rs` : tous les chemins (paquet Attack, Interact, transaction Bedrock) y passent.
- Pourquoi : un joueur elimine reste spectateur et pouvait quand meme frapper et repousser joueurs et mobs.
- Fichiers : `crates/pumpkin-core/src/entity/player.rs` (+ test `only_spectators_cannot_attack` sur la fonction pure `may_attack`).
- Limites : le test porte sur la regle, pas sur un paquet reel.
- Proposable upstream : oui.


### Patch 15 : pas de recul si les degats d'explosion sont annules

- Quoi : dans `Explosion::damage_entities`, si l'explosion a tente d'infliger des degats et que `damage_with_context` renvoie `false` (evenement `entity-damage` / `entity-damage-by-entity` annule, ou degats refuses), l'entite n'est plus repoussee (et ne memorise pas d'impulsion). Une entite qui ne doit pas subir de degats (`should_damage_entity` faux, ex. vent) est repoussee comme avant.
- Pourquoi : un mode qui annule les degats natifs pour appliquer son propre recul obtenait un recul double ; Paper ne repousse pas si `EntityDamageEvent` est annule.
- Fichiers : `crates/pumpkin-core/src/world/explosion.rs` (+ test `refused_damage_cancels_the_knockback` sur la regle pure `knockback_allowed`).
- Limites : tout refus de degats (pas seulement l'annulation par plugin, ex. entite invulnerable) supprime aussi le recul.
- Proposable upstream : oui, a discuter (changement de comportement vanilla pour les entites invulnerables).


### Patch 16 : clic gauche sur un bloc depuis le balancement du bras

- Quoi : `handle_swing_arm` tirait `LeftClickAir` sur un rayon sans bloc, mais rien pour un bloc touche. En ADVENTURE, quand le bloc ne peut pas etre mine (`cannot_mine_block`), il tire maintenant `PlayerInteractEvent` `LeftClickBlock` avec le bloc et sa position, comme `handleAnimate` de Paper ; `cancelled` est lu comme pour l'air.
- Pourquoi : un client vanilla en ADVENTURE ne mine pas, il agite seulement le bras : aucun `left-click-block` n'arrivait au plugin (le missile de SheepWars en depend).
- Fichiers : `crates/pumpkin-core/src/net/java/play/swing_arm.rs` (+ test `swing_is_a_left_click_only_in_adventure_on_unbreakable_blocks` sur la regle pure `left_click_block_from_swing`).
- Limites : pas de face touchee dans l'evenement (le constructeur n'en porte pas) ; Java seulement. Si le bloc est minable, le paquet de minage tire l'evenement : pas de doublon.
- Proposable upstream : oui.


### Patch 18 : `hide-player` effectif

- Quoi : `Player::hide_player` ne faisait qu'enregistrer l'UUID, jamais lu. Il retire maintenant l'entite du suivi de l'observateur (`TrackedEntity::remove_player` : paquet de destruction) et sa ligne de la tab list (`CRemovePlayerInfo`) ; `TrackedEntity::broadcast_to_player` refuse tout joueur cache (donc pas de re-spawn au deplacement ou au changement de chunk). `show_player` renvoie d'abord la ligne de tab list (`World::send_tab_list_entry`, Java supprime les spawns sans elle) puis relance le suivi (`update_player`).
- Pourquoi : un mode (Loup-Garou) masque les dormeurs aux autres joueurs ; le joueur cache restait visible.
- Fichiers : `crates/pumpkin-core/src/entity/player.rs`, `world/entity_tracker.rs` (+ tests `a_hidden_player_is_never_visible` et `spectators_are_seen_only_by_spectators` sur la regle pure `player_visible_to`), `world/mod.rs`.
- Limites : le retrait/renvoi de la tab list n'est fait que pour les clients Java ; un joueur cache qui rejoint apres coup, ou change de monde, reste soumis au filtre du suivi mais sa ligne de tab list peut reapparaitre. Pas de test de bout en bout (aucun joueur factice dans le cœur).
- Proposable upstream : oui.


### Patch 19 : degats de la bordure du monde

- Quoi : un joueur dont la position est au-dela de la zone de securite de la bordure (`buffer`, 5 blocs par defaut) subit chaque tick `max(1, floor(-(distance a la bordure + zone de securite) x degats par bloc))` de type `outside_border`, comme `LivingEntity.baseTick` vanilla (joueurs seulement, apres le test de suffocation). `Worldborder::new` prend les valeurs par defaut vanilla (0,2 degat par bloc, zone de securite de 5) au lieu de 0 : une bordure posee par un plugin (`set-size`) ou par `/worldborder` blesse desormais.
- Pourquoi : un mode (Arena) reduit la bordure en fin de manche et attend que les joueurs hors zone prennent des degats comme avec Paper ; Pumpkin n'en infligeait aucun (le champ `damage_per_block` n'etait lu nulle part).
- Fichiers : `crates/pumpkin-core/src/world/border.rs` (`outside_damage` + test `border_damage_follows_the_vanilla_formula`), `entity/living.rs`.
- Limites : le test vanilla `isWithinBounds(boite)` n'est pas refait (la distance du point suffit des que la zone de securite est >= 0) ; les degats suivent `new_diameter` (la bordure ne s'interpole pas cote serveur, comportement existant) ; les valeurs de `level.dat` (`BorderDamagePerBlock`, `BorderSafeZone`) ne sont toujours pas relues.
- Proposable upstream : oui (fidelite vanilla).
### Patch 20 : degats finaux dans `entity-damage-event`

- Quoi : `entity-damage-event-data` et `entity-damage-by-entity-event-data` (WIT v0.2) portent `final-damage: f32` (ce qui sera retire a la vie : casque x0,75, cooldown de coup, armure et robustesse, resistance, protections enchantees, absorption) et `health: f32` (vie de la victime au moment du coup). `LivingEntity::preview_final_damage` rejoue le pipeline de `damage_with_context` sans effet de bord (pas d'usure d'armure, pas de statistique) ; `get_damage_after_armor_absorb` et `get_damage_after_magic_absorb` sont decoupes en une partie pure reutilisee. Les deux champs sont informatifs : les relire dans le plugin n'a aucun effet, `damage` reste le champ a modifier.
- Pourquoi : GArena et BedWars annulent un coup mortel (`vie <= degat final`) pour que le joueur ne passe jamais par l'ecran de mort. Avec le montant brut le mode devait estimer l'armure. Cela couvre aussi le besoin « mort annulable » : le plugin annule lui-meme l'evenement de degats quand `final-damage >= health`.
- Fichiers : `crates/pumpkin-core/src/entity/living.rs` (+ test `preview_final_damage_matches_what_reaches_the_health`), `plugin/api/events/entity/entity_damage*.rs`, `crates/pumpkin-plugin-wit/v0.2/event.wit`, `crates/pumpkin-wasm-host-v0_2/src/events/entity.rs`.
- Limites : le blocage au bouclier n'est pas previsualise (effets de bord) ; un plugin qui change `damage` dans le premier evenement voit le second recalculer `final-damage` sur le nouveau montant ; `entity-damage-by-block-event` n'a pas les champs ; les entites sans vie (item, orbe) recoivent `final-damage` = `damage` et `health` = 0.
- Proposable upstream : oui (champ ajoute, changement cassant du WIT v0.2 pour les plugins qui construisent l'enregistrement).
### Patch 21 : laisse (`set-leash-holder`, `get-leash-holder`, `get-leashed-entities`)

- Quoi : WIT v0.2, ajout seulement, avec les noms et signatures de la PR upstream Pumpkin-MC/Pumpkin#3927 (ouverte, non fusionnee) : `entity.is-leashed() -> bool`, `entity.get-leash-holder() -> option<entity>`, `entity.get-leashed-entities() -> list<entity>` et `mob.set-leash-holder(option<entity>)` (laisse ou, avec `none`, detache). Le code hote est reecrit chez nous : le cœur garde le detenteur en `Weak`, on passe donc par `Entity::get_leash_holder`, et `get-leashed-entities` parcourt les entites et joueurs du monde. `leash_to` / `unleash` du cœur tirent leurs evenements (`PlayerLeashEntityEvent`, `EntityUnleashEvent`) comme d'habitude ; un plugin relit `is-leashed` pour savoir si un gestionnaire a annule.
- Pourquoi : le largage de coffre de GArena suspend le coffre sous 5 poulets relies par des laisses a un armor stand (`setLeashHolder`).
- Fichiers : `crates/pumpkin-plugin-wit/v0.2/world.wit`, `crates/pumpkin-wasm-host-v0_2/src/entity.rs` et `mob.rs`. Aucune modification du cœur.
- Limites : pas de test automatique (aucun composant invite) ; la distance de rupture de la laisse et la chute du detenteur restent celles du cœur ; `unleash` ne fait pas tomber l'objet laisse ; `set-leash-holder` n'est que sur `mob` (comme la PR upstream) : un joueur ou un armor stand ne peut pas etre le laisse.
- Proposable upstream : sans objet (la PR #3927 existe) ; a la mise a jour, garder la version upstream si elle est fusionnee.
### Patch 22 : `entity-change-block-event` a l'atterrissage d'un bloc qui tombe

- Quoi : `FallingBlockEntity::tick` tire `EntityChangeBlockEvent` (position d'arrivee, bloc pose) juste avant `set_block_state`. Annule : le bloc ne se pose pas et tombe en objet (comportement Paper), l'entite est retiree.
- Pourquoi : GArena memorise la position d'arrivee de la poudre de beton (`onEntityChangeBlock`) pour restaurer la carte a la fin de la manche ; sans l'evenement, les blocs tombes restaient d'une manche a l'autre.
- Fichiers : `crates/pumpkin-core/src/entity/falling.rs`. WIT inchangee (l'enregistrement existait deja).
- Source : l'idee (evenement a l'atterrissage) existe dans le fork ArkFlame/Kabocha (GPL v3, `falling.rs`) ; le code est reecrit ici, sans copie, sur le modele de `pick_up_block.rs`.
- Limites : pas de test unitaire (la boucle de tick demande un monde complet) ; le nom du bloc est celui apres solidification (poudre -> beton).
### Patch 23 : blocs et proprietaire dans `entity-explode-event`

- Quoi : `entity-explode-event-data` porte `blocks: list<block-pos>` (blocs que l'explosion va detruire, calcules avant l'evenement par `Explosion::get_blocks_to_destroy`) et `owner-id: option<s32>` (entite creditee : celui qui a allume la TNT, tire la boule de feu). Le plugin retire des entrees pour epargner des blocs ; `Explosion::explode` recoit l'ensemble reduit et ne recalcule rien. Vide pour `interaction::none`.
- Pourquoi : BedWars ne laisse partir que les blocs poses par un joueur (laine, toile, feuilles) et jamais un lit ; le mode annulait l'explosion et recassait une sphere a la main, sans la geometrie ni les drops vanilla.
- Fichiers : `crates/pumpkin-core/src/world/explosion.rs`, `world/mod.rs` (`run_explosion`), `plugin/api/events/entity/entity_explode.rs`, `event.wit`, `crates/pumpkin-wasm-host-v0_2/src/events/entity.rs`.
- Limites : seules les entrees d'origine comptent (un bloc ajoute est ignore) ; les blocs sont calcules avant les degats aux entites (ordre vanilla) ; `block-explode-event` n'est pas change ; pas de test unitaire dedie (la logique est un `retain`).
### Patch 24 : proprietaire d'une entite et TNT amorcee

- Quoi : `entity.get-owner() -> option<entity>` et `entity.set-owner(option<entity>) -> bool` (projectiles et TNT amorcee ; faux pour les autres entites), `world.spawn-primed-tnt(pos, fuse-ticks, owner) -> option<entity>`. Cote cœur : `EntityBase::set_owner_entity`, `ProjectileOwner::set_owner`, `get_owner_entity` implemente pour `TNTEntity`.
- Pourquoi : BedWars credite les morts par TNT, boule de feu ou fleche a leur proprietaire (`TNTPrimed.getSource`, `Projectile.getShooter`) ; le mode tenait une table id -> uuid, aveugle aux fleches.
- Fichiers : `crates/pumpkin-core/src/entity/mod.rs`, `tnt.rs`, `projectile/owner.rs`, `crates/pumpkin-plugin-wit/v0.2/world.wit`, `crates/pumpkin-wasm-host-v0_2/src/entity.rs` et `world.rs`.
- Limites : pas de test automatique ; `spawn-primed-tnt` utilise la puissance par defaut (4) et ne lui donne pas de vitesse initiale ; un `EntitySpawnEvent` annule renvoie `none`.
- Proposable upstream : oui.
### Patch 25 : `player.launch-fireball`

- Quoi : `player.launch-fireball(power, incendiary, speed) -> option<entity>` (asynchrone) lance une boule de feu depuis les yeux du joueur dans sa ligne de visee, creditee au joueur. `FireballEntity` gagne `incendiary` (l'explosion pose du feu, via `Explosion::with_fire` du patch 13) et `set_speed` (acceleration en blocs par tick, 0,1 par defaut ; zero ou moins = defaut).
- Pourquoi : la boutique de BedWars vend une boule de feu de puissance 2, non incendiaire ; le mode lancait une boule vanilla et recreait l'explosion.
- Fichiers : `crates/pumpkin-core/src/entity/projectile/fireball.rs`, `crates/pumpkin-plugin-wit/v0.2/player.wit`, `crates/pumpkin-wasm-host-v0_2/src/player.rs`.
- Limites : `launch-projectile` reste un stub renvoyant `none` ; pas de test automatique ; l'explosion de la boule garde l'interaction `Mob` (regle `mobGriefing`).
- Proposable upstream : oui (apres le patch 13, dont il depend pour le feu).
### Patch 26 : `projectile-launch-event` pour tous les projectiles lances

- Quoi : `ThrownItemEntity::owned` (point commun de la perle, de la boule de neige, de l'oeuf, des potions, de la boule de feu, du crâne de wither...) tire `ProjectileLaunchEvent` avec le tireur. La fleche et le trident tiraient deja le leur.
- Pourquoi : BedWars compte les perles lancees (`pearlsThrown`) ; l'evenement ne tirait que pour fleche et trident.
- Fichiers : `crates/pumpkin-core/src/entity/projectile/mod.rs`.
- Limites : l'entite n'est pas encore apparue : `cancelled` n'est pas lu (comme pour la fleche) ; tire aussi pour les tirs de mobs (blaze, ghast) comme Paper ; pas de test unitaire.
- Proposable upstream : oui.

### Patch 27 : activation du combat PvP 1.8

- Quoi : `crates/pumpkin-config/src/pvp.rs` gagne `combat: CombatMode` (`"modern"` par defaut, `"legacy_1_8"`), range sous `[pvp]` de `pumpkin.toml`. `World::combat_mode()` lit ce reglage : point d'acces unique, pour qu'une surcharge par monde puisse arriver sans toucher aux appelants. Aucun changement de comportement tant que le reglage reste `modern`.
- Pourquoi : un serveur Agones heberge un seul mode ; Arena (et plus tard BedWars) jouent le combat 1.8, le lobby et les autres modes gardent le moderne. Les formules arrivent dans les patchs 28 (melee) et 29 (recul).
- Fichiers : `crates/pumpkin-config/src/pvp.rs`, `lib.rs`, `crates/pumpkin-core/src/world/mod.rs`. WIT inchangee.
- Limites : portee serveur entier, pas par monde. Propre au fork (jamais propose upstream).

### Patch 28 : melee 1.8

- Quoi : quand `[pvp] combat = "legacy_1_8"` (patch 27), `Player::attack` passe a `attack_legacy` (`entity/player/attack_legacy.rs`) : aucune recharge (ni garde `minimum_attack_charge`), aucun balayage, aucun son d'attaque ; valeur d'attaque de l'outil tenu prise dans la table 1.8 (epee 4 + materiau, hache 3 +, pioche 2 +, pelle 1 +, or comme le bois ; ajoutee a la base 1,0) tant que le plugin n'a pas redefini les `attribute_modifiers` de la pile ; Force = `x (1 + 1,3 (niv))` et Faiblesse = `- 0,5 (niv)` avant les multiplicateurs ; critique 1.8 (chute, ni au sol, ni echelle, ni eau, ni Cecite, ni monture, cible vivante ; le sprint n'empeche pas) a `x 1,5` AVANT l'ajout des enchantements ; Tranchant 1,25, Chatiment et Fleau 2,5 par niveau ; animations de critique 4 (physique) et 5 (magique, si enchantement) envoyees apres la vitesse de la victime ; epuisement 0,3 ; la base `attack_speed` du joueur est poussee a 1024 (tick du joueur) pour que le client n'affiche plus la jauge. Les formules sont des fonctions pures dans `entity/combat_legacy.rs`, testees contre les vecteurs D1 a D4 de la spec.
- Pourquoi : Arena rejoue le PvP 1.8 ; le moderne divise les degats par la recharge et n'a ni les memes valeurs d'armes ni les memes enchantements.
- Fichiers : `crates/pumpkin-core/src/entity/combat_legacy.rs` (nouveau), `entity/player/attack_legacy.rs` (nouveau), aiguillage de 5 lignes dans `Player::attack`, une ligne dans le tick du joueur, `entity/mod.rs`. Les formules viennent des faits du jeu 1.8 (aucun code Mojang copie).
- Limites : invulnerabilite, armure 1.8, blocage et projectiles restent ceux du moderne (lots L4 a L7) ; Aura de feu via `on_post_attack` moderne (sans le `setFire(1)` prealable) ; masse, lance, trident et netherite gardent leurs valeurs modernes ; pas de test d'integration (monde complet requis), le banc Mineflayer verifiera.

### Patch 29 : recul et sprint 1.8

- Quoi : en mode `legacy_1_8`, `LivingEntity::deal_default_knockback` passe a `deal_default_knockback_legacy` (`entity/combat_legacy_hit.rs`) : direction = position de l'entite source moins celle de la victime (le tireur pour un projectile, aleatoire si les deux sont presque confondus), jet de resistance tout ou rien (`rand < resistance` annule le recul), puis `m = m / 2` sur les trois axes, `-dir x 0,4F`, `+0,4F` vertical et plafond 0,4 : une victime en l'air est relancee, une victime immobile au sol recoit `(0 ; 0,3608 ; 0,4)`. Dans `attack_legacy`, recul supplementaire `i = niveau de Recul + 1 si l'attaquant sprinte` : `+(-sin(lacet) i 0,5 ; 0,1 ; cos(lacet) i 0,5)` ajoute (+0,1 vertical une seule fois), sans resistance, sur tout coup ACCEPTE (un coup partiel pendant l'invulnerabilite le laisse dans le fantome serveur sans paquet) ; vitesse serveur de l'attaquant `x 0,6` en X/Z et `set_sprinting(false)` apres le coup (le W-tap redevient necessaire) ; la vitesse envoyee a la victime est bornee a +-3,9 ; `Player::jump` donne au fantome serveur l'impulsion 1.8 (0,42 + 0,1 par niveau de Saut, +0,2 le long du lacet en sprint). Ordre des paquets : evenements de degats, vitesse de la victime, animations de critique, metadonnee de sprint de l'attaquant.
- Pourquoi : c'est le ressenti du combat 1.8 (combos en l'air, bonus de sprint, W-tap). Le moderne ne releve pas en l'air, divise deux fois la vitesse en sprint et ne coupe jamais le sprint de l'attaquant.
- Fichiers : `crates/pumpkin-core/src/entity/combat_legacy.rs` (formules : `base_knockback`, `extra_knockback`, `jump_motion`...), `entity/combat_legacy_hit.rs` (nouveau), `entity/player/attack_legacy.rs`, aiguillages dans `LivingEntity::deal_default_knockback` et `Player::jump`. Les evenements de plugin `entity-knockback*` et `player-velocity` sont tires comme sur le chemin moderne (le recul supplementaire est un evenement a part, comme avant).
- Limites : `sin` et `cos` exacts au lieu de la table de 1.8 (ecart < 1e-4, sous le critere de 2,5e-4 du banc) ; le fantome n'est pas verifie tick par tick (le banc mesurera) ; le recul d'explosion, de canne et des fleches (Frappe) reste a faire (lots L6, L7, L9) ; le client 26.x decide seul de son ralentissement et de la relance de son sprint.

### Patch 30 : `hide-player` sans fuite de spawn

- Quoi : `TrackedEntity::update_player_in_view` relit la liste des caches (`broadcast_to_player`) sous le verrou d'ecriture de `seen_by` au moment d'inserer l'observateur, puis une derniere fois apres l'envoi du spawn (`add_pairing`) : un `hide_player` qui passait entre la premiere verification et l'insertion trouvait `seen_by` vide, son `remove_player` ne faisait rien et le spawn partait quand meme. Tout chemin qui (re)cree une entite chez un observateur passe par ce point (ajout d'entite, changement de chunk, respawn, repairage apres changement de monde, passage en spectateur, teleportation).
- Pourquoi : Loup-Garou voyait 7 `spawn_entity` de joueurs caches chez un mort passe spectateur et teleporte.
- Fichiers : `crates/pumpkin-core/src/world/entity_tracker.rs`.
- Limites : la lecture du code montre que tous les chemins de spawn de joueur passaient deja par le filtre ; la fuite retrouvee est cette course (le passage en spectateur concentre les evenements dans le meme tick). Non reproduite en banc, pas de test unitaire (aucun joueur factice dans le coeur). La ligne de tab list envoyee a un joueur qui rejoint reste inchangee.
- Proposable upstream : oui.

### Patch 31 : particules avec donnees (`spawn-particle-data`, `spawn-item-particle`)

- Quoi : `particles.wit` gagne `dust-data`, `dust-transition-data`, `block-state-data`, `color-data` et la variante `particle-data` (`dust`, `dust-color-transition`, `block-state`, `color`). `world` gagne `spawn-particle-data(data, pos, offset, max-speed, count) -> result<_, string>` et `spawn-item-particle(item-id, ...) -> result<_, string>`. L'hote encode les options (couleur RGB ou ARGB en entier 32 bits, taille en `f32`, etat de bloc en VarInt) ; `block-state` n'accepte que `block`, `block-marker`, `falling-dust`, `dust-pillar`, `block-crumble` et `color` que `entity-effect`, `tinted-leaves`, `flash` (erreur sinon). `World::spawn_particle_with_data` envoie le paquet.
- Pourquoi : `spawn-particle` envoyait toujours des donnees vides : `dust` (la particule la plus utilisee des montures), `block`, `item` et `entity-effect` etaient invalides. Additif : `spawn-particle` et l'enumeration `particle` ne changent pas, les plugins compiles restent valides.
- Fichiers : `crates/pumpkin-plugin-wit/v0.2/particles.wit`, `world.wit`, `crates/pumpkin-wasm-host-v0_2/src/world.rs` (encodeur pur + test), `crates/pumpkin-core/src/world/mod.rs`.
- Limites : version par monde seulement (pas de variante par joueur) ; `item` sans composants (une pile de 1) ; `effect`, `instant-effect`, `trail`, `vibration`, `sculk-charge`, `shriek` restent non envoyables avec donnees.
- Proposable upstream : oui.

### Patch 32 : `count-item` accepte `minecraft:`

- Quoi : `Inventory::count_item` reutilise `item_id_matches` (comme `remove-by-id`) : l'identifiant est accepte avec ou sans espace de noms.
- Pourquoi : `count-item("minecraft:iron_ingot")` rendait 0 (BedWars).
- Fichiers : `crates/pumpkin-wasm-host-v0_2/src/inventory.rs` (+ test).
- Limites : aucune.
- Proposable upstream : oui.

### Patch 33 : chaine de degats 1.8 (L4)

- Quoi : en mode `legacy_1_8`, l'armure reduit de 4 % par point (`d x (25 - points)/25`, sans robustesse), la Protection se calcule comme en 1.8 (points `floor((6 + niv^2)/3 x k)` par piece : Protection 0,75, Feu 1,25 contre le feu, Chute 2,5 contre les chutes, Explosion 1,5, Projectile 1,5 ; somme plafonnee a 25 puis tirage `ceil(s/2) + rand[0, floor(s/2)]` plafonne a 20 ; l'apercu envoye aux plugins prend la moyenne, sans tirer) et l'epuisement par coup recu vaut 0,3 (0 pour les sources qui ignorent l'armure). Fonctions pures dans `combat_legacy.rs` (`armor_reduced`, `resistance_reduced`, `protection_points`, `protection_roll`, `protection_mean`, `protection_reduced`, `block_reduced`, `armor_wear`, `invulnerability`), testees contre D5, D6, D7, D8, D9 et P5.
- Pourquoi : les kits d'Arena portent des armures en diamant ; avec la robustesse moderne le diamant reduit bien plus qu'en 1.8.
- Fichiers : `crates/pumpkin-core/src/entity/combat_legacy.rs`, `entity/living.rs` (branches dans `get_damage_after_armor_absorb`, `magic_reduced_damage`, epuisement).
- Limites : la fenetre d'invulnerabilite du moderne (compteur > 10, seul le surplus passe, brut memorise apres le casque) est deja la regle 1.8 : inchangee ; l'usure `max(1, floor(d/4))` est deja celle du moderne ; `block_reduced` et `invulnerability` sont prets pour le blocage a l'epee (L5, non fait : composants `consumable`/`attack_range` et utilisation de 72000 ticks restent a faire) ; les sources « sans armure » suivent la balise `bypasses_armor` moderne ; la Resistance garde le code moderne (meme formule).
- Propre au fork (jamais propose upstream).

### Patch 34 : gravite du fantome du joueur et attribut de degats a jour

- Quoi : (E1) `impl EntityBase for Player` renvoie l'attribut `GRAVITY` pour `get_gravity` (le defaut du trait est 0) : le fantome serveur d'un joueur tombe (`(vy - 0,08) x 0,98` par tick) et le recul 1.8 part de la vraie vitesse verticale, `(0 ; 0,36075 ; 0,4)` au sol et `0,46075` en sprint au lieu de 0,4 et 0,5, et une victime en l'air n'est plus relancee a 0,4 a tout coup. Le moderne passe par le meme code et en profite (son recul vertical vaut `(vy/2 + 0,4)` puis plafond, comme en vanilla). (E2) `update_weapon_attributes` est rappelee au debut des deux chemins d'attaque (legacy et moderne) : l'attribut `ATTACK_DAMAGE` suit la pile tenue meme apres un `/give` ou un `set_slot` dans la case deja selectionnee, au lieu de garder le modificateur de l'objet precedent.
- Pourquoi : mesures du banc contre Paper 1.8.8 (s1-s4, st1) ; les combos en l'air dependent de la vitesse verticale de la victime.
- Fichiers : `crates/pumpkin-core/src/entity/player.rs`, `entity/living.rs` (visibilite), `entity/player/attack_legacy.rs`, test `e1_airborne_victim_uses_real_vertical_motion` dans `entity/combat_legacy.rs`.
- Limites : residu mesure en l'air (la victime en plein saut a 6 et 9 ticks : 0,32-0,36 et 0,249 au lieu de 0,4 et 0,285, environ un tick d'avance du fantome) ; les tests sont purs (pas de joueur sans monde), la preuve complete est au banc (`comparaison-lot2.md`).
### Patch 35 : blocage a l'epee et portee 1.8

- Quoi : en mode `legacy_1_8`, un clic droit avec une epee lance une utilisation de 72 000 ticks (`use_item`, sans `consumable` cote serveur : l'epee n'est jamais mangee) ; tant qu'elle dure, `LivingEntity::is_blocking_with_sword` est vrai et la chaine de degats applique `(1 + d) / 2` sur les degats qui passent (apres l'invulnerabilite, avant l'armure), de toutes les directions, sauf pour les sources `bypasses_armor` (1.8 « sans armure »). Le recul n'est pas reduit, l'epee ne s'use pas. Vers un client Java, `ItemStackSerializer` ajoute aux epees qui n'ont pas deja ces composants `consumable { animation block, 2 592 000 s, sans son ni particules }` (pose de blocage, ralentissement) et `attack_range { portee 3,0 (6,0 en creatif), marge de boite 0,1 }` (la marge 1.8 ; le client 26.x n'en a pas sans ce composant). `OptionalItemStackHash::hash_equals` compare avec la meme pile, sinon l'inventaire se resynchroniserait a chaque clic. Le drapeau est pose une fois dans `Server::new` (`pumpkin_protocol::codec::item_stack_seralizer::set_legacy_sword_components`).
- Pourquoi : le block-hit et le blocage des kits d'Arena (`(1+d)/2` dans toutes les directions) ; le client 26.x n'a pas d'action « bloquer » pour une epee, `consumable` a animation `block` est le contournement d'OCM.
- Fichiers : `crates/pumpkin-protocol/src/codec/item_stack_seralizer.rs` (`wire_stack`, test), `crates/pumpkin-core/src/net/java/play/use_item.rs`, `entity/living.rs`, `server/mod.rs`.
- Limites : non verifie avec un vrai client 26.x (le banc Mineflayer ne voit ni la pose ni le ralentissement) ; le sprint du client au block-hit n'est pas force par le serveur (le banc Paper le laisse vrai) ; pas de garde de 50 ms apres un coup de bras ; une epee que le client renvoie en creatif peut garder les composants ajoutes ; les gabarits d'echange et de recette n'en portent pas.
- Propre au fork (jamais propose upstream).

### Patch 36 : projectiles 1.8 (L6)

- Quoi : en mode `legacy_1_8`, les projectiles suivent la physique de 1.8 (`entity/projectile_legacy.rs`, fonctions pures testees contre P1 a P11 : charge de l'arc, trajectoire de la fleche, de la boule de neige, de l'oeuf et de la perle, fleche dans l'eau, decalage de depart, direction, imprecision, Frappe). Depart a l'oeil, 0,1 plus bas et 0,16 sur le cote (`x -= cos(lacet) x 0,16`) ; imprecision gaussienne `0,0075` (au lieu de la triangulaire `0,0172`) ; aucune vitesse heritee du tireur ; objets lances (boule de neige, oeuf, perle, potion) : deplacement, puis trainee, puis gravite (le moderne fait gravite, trainee, deplacement : un tick de chute d'ecart) ; fleche dans l'eau : trainee 0,6 apres le deplacement ; marge de collision constante 0,3 (le moderne la fait croitre de 0 a 0,3 entre les ticks 2 et 8) ; le tireur n'est touchable qu'apres 5 ticks de vol, ou qu'elle soit ; Frappe sans la resistance au recul (`niveau x 0,6` le long du vol, `+0,1` en Y) ; potion jetable : boite `+-4, +-2, +-4` autour de la position de depart du tick, intensite 1,0 pour l'entite touchee. Les coups a 0 degat (boule de neige, oeuf, perle) passent comme sous PaperSpigot 1.8.8 : recul de base depuis le lanceur (chaine du patch 29).
- Pourquoi : arcs, boules de neige et perles des kits d'Arena et de BedWars ; le moderne change la portee, la chute et l'imprecision.
- Fichiers : `crates/pumpkin-core/src/entity/projectile_legacy.rs` (nouveau), `entity/projectile/mod.rs` (`ThrownItemEntity`, marge), `abstract_arrow.rs` (eau, marge), `arrow.rs` (depart, imprecision, Frappe), `owner.rs` (`can_hit_projectile`), `splash_potion.rs`.
- Limites : `sin`/`cos` exacts au lieu de la table 1.8 (ecart < 1e-4) ; la vitesse de la fleche en vol est diffusee a chaque tick (1.8 : sans vitesse, tous les 20 ticks) ; Flamme, fleche refusee (rebond) et projectiles de mobs inchanges ; la fiole d'experience et la charge de vent prennent aussi le nouvel ordre de tick ; potion jetable sans scenario de banc ; un client 26.x simule les objets lances dans l'ordre moderne entre deux paquets (ecart visuel d'environ un tick de chute, corrige par la vitesse envoyee a chaque tick) ; mesures contre Paper : arc, boule de neige, oeuf et perle conformes (`comparaison-lot3.md`).
- Propre au fork (jamais propose upstream).

### Patch 37 : canne a peche 1.8 (L7)

- Quoi : en mode `legacy_1_8`, la canne part de l'oeil (decalage 0,16, vitesse 1,5, imprecision gaussienne 0,0075), vole en deplacement, gravite 0,04 puis trainee 0,92 (0,5 au sol ou contre un mur) avec flottaison `0,04 x (2 x immersion - 1)` dans l'eau (`projectile_legacy::rod_step`, testee contre P3, P13 et P14 : retombee de 1,52 bloc au tick 11, environ 11,3 blocs sur sol plat contre environ 8 en moderne). Toucher une entite est un coup a 0 degat depuis le pecheur : eclair, recul de base 0,4, fenetre d'invulnerabilite (combo canne) ; un coup refuse n'accroche pas. Ramener ne tire jamais un joueur. Le flotteur diffuse sa vitesse a chaque tick et disparait si le pecheur ne tient plus la canne, meurt ou s'eloigne de plus de 32 blocs.
- Pourquoi : la canne des kits d'Arena (combo canne et ecart de portee).
- Fichiers : `crates/pumpkin-core/src/entity/projectile/fishing_bobber.rs`, `item/items/fishing_rod.rs`, `entity/projectile_legacy.rs`.
- Limites : l'immersion est tout ou rien (1.8 echantillonne 5 tranches de la boite) ; le flotteur ne se fige plus au sol en legacy (il glisse avec la trainee 0,5, comme en 1.8) ; la peche (attente, morsure) garde le code moderne ; la position du flotteur accroche n'est pas resynchronisee (le client le place sur l'entite accrochee) ; mesure au banc : portee 10,9 a 11,3 blocs (Paper 10,8 a 11,3, moderne 8,2).
- Propre au fork (jamais propose upstream).

### Patch 38 : fantome du joueur en l'air, parite Paper (E3)

- Quoi : en mode `legacy_1_8`, (1) `jump_legacy` leve le mouvement du fantome d'un pas (`ghost_jump_lead` : `v / 0,98 + 0,08` en vertical, `/ 0,91` en horizontal) : 1.8 traite le paquet du saut apres la mise a jour du tick, ici avant, donc le premier pas de chute tombait un tick trop tot ; (2) `Entity::check_zero_velo` remet a 0 chaque axe sous 0,005 (le moderne : 0,003 et horizontal groupe pour les joueurs), ce qui annule l'apogee `0,0038` du saut comme en 1.8.
- Pourquoi : mesure en release au banc (E3 du lot 2) : la victime en plein saut recevait un recul vertical d'un pas de chute trop bas (0,3238 au lieu de 0,36075 a 7 ticks). Apres le correctif : 0,3608 ; 0,3224 ; 0,2847 ; 0,2478 a 7, 8, 9 et 10 ticks = Paper.
- Fichiers : `crates/pumpkin-core/src/entity/combat_legacy.rs` (`ghost_jump_lead`, `ZERO_MOTION_THRESHOLD`, test `e3_...`), `entity/player/attack_legacy.rs`, `entity/mod.rs`.
- Limites : Pumpkin traite les paquets a l'arrivee et non au debut du tick : un coup tombe parfois un tick de fantome plus tot (jitter d'un pas) ; le seuil 0,005 s'applique a toute entite vivante du monde legacy.
- Propre au fork (jamais propose upstream).

### Patch 39 : `owner-id` de `entity-explode-event` sans bloc touche

- Quoi : `run_explosion` ne posait `owner_id` que dans `with_blocks`, appele seulement si `explosion.touches_blocks()`. Une boule de feu explose en `ExplosionInteraction::Mob`, qui garde les blocs quand `mobGriefing` est coupe : l'evenement arrivait sans proprietaire alors que `indirect_source` le connait. L'evenement est construit avec le proprietaire (`World::explosion_event`).
- Pourquoi : credit de kill par boule de feu (BedWars), tous les modes.
- Fichiers : `crates/pumpkin-core/src/world/mod.rs`, `plugin/api/events/entity/entity_explode.rs` (test `explosion_event_carries_the_owner_even_when_it_touches_no_blocks`).
- Propre au fork.

### Patch 40 : faim et regeneration 1.8 (L8)

- Quoi : en `legacy_1_8`, `FoodStats.onUpdate` de 1.8 : +1 PV tous les 80 ticks a faim >= 18 pour 3,0 d'epuisement, quelle que soit la saturation (pas de regeneration rapide de la 1.9) ; epuisement au-dessus de 4 : saturation puis faim ; famine toutes les 80 ticks a faim 0. Fonction pure `legacy_step`, 3 tests. Mesure au banc : 5 gains espaces de 4 s, comme Paper.
- Fichiers : `crates/pumpkin-core/src/entity/hunger.rs`.
- Limites : les pommes et la saturation des aliments gardent les valeurs modernes.
- Propre au fork.

### Patch 41 : explosions 1.8 (L9)

- Quoi : en `legacy_1_8`, `Explosion.doExplosionA` de 1.8 sur les entites : degats `(int)((d10^2 + d10)/2 * 8 * rayon + 1)` avec `d10 = (1 - distance/rayon) * exposition` (au moins 1 dans le rayon, meme sans exposition), recul `direction * d10` (la Protection contre les explosions arrondit a 0 en 1.8 : elle ne reduit que les degats, par la chaine L4), sans resistance au recul ni pour un joueur creatif, SPIGOT-949 (la fenetre d'invulnerabilite n'annule pas le recul, la TNT amorcee est toujours poussee).
- Fichiers : `crates/pumpkin-core/src/world/explosion.rs`, `entity/combat_legacy.rs` (`explosion_damage`, `explosion_push_reduced`, tests), `entity/living.rs`.
- Propre au fork. Remarque : le chemin moderne multiplie par `7 * puissance` ou vanilla utilise `7 * rayon` (a verifier, non touche).

### Patch 42 : suivi recalcule au changement de mode de l'observateur

- Quoi : un spectateur n'est suivi que par les spectateurs (conforme a vanilla), mais `set_gamemode` ne relancait jamais le suivi : un joueur qui passait spectateur ne recevait pas les autres spectateurs (et les autres gardaient une vue perimee de lui) tant que personne ne bougeait ; `show_player` sortait tot si rien n'etait masque. `set_gamemode` relance maintenant `update_players` (le joueur comme cible) et `update_player` (comme observateur) ; `show_player` reevalue la cible meme non masquee. Compatible avec `hide-player` (la liste masquee reste lue par `broadcast_to_player`).
- Verification : sonde `spectator-retrack.js` (spectateur cible deja la a la connexion, l'observateur passe spectateur sans que personne ne bouge) : avant, il ne le voyait jamais ; apres, il le voit et le perd au retour en survie.
- Fichiers : `crates/pumpkin-core/src/entity/player.rs`.
- Propre au fork (proposable).

### Patch 43 : centres d'explosion 1.8

- Quoi : en `legacy_1_8`, la TNT amorcee explose a `y + hauteur/2` (Spigot 1.8.8 ; 4,49 pour une TNT en y = 4, contre `0,0625 * hauteur` en moderne) et la boule de feu a sa position avant le pas qui touche (3,92 contre la face du mur a 4,0 chez Paper).
- Fichiers : `crates/pumpkin-core/src/entity/tnt.rs`, `entity/projectile/fireball.rs`.
- Propre au fork.

### Patch 44 : rangee des pieds de l'exposition d'explosion

- Quoi : la marche de rayon moderne part 1e-7 derriere son origine : un echantillon pose sur la face superieure du sol (la rangee des pieds d'une entite au sol) demarre dans le sol et est bloque, soit 0,8 de l'exposition (poussee et degats) contre 1,0 chez Paper. Les echantillons sont releves de 1e-6 en `legacy_1_8` seulement.
- Fichiers : `crates/pumpkin-core/src/world/explosion.rs`.
- Propre au fork.

### Patch 47 : retrait d'un vehicule sans attendre `entity-dismount`

- Quoi : `World::remove_entity` ejecte les passagers par `Entity::remove_passenger_on_vehicle_removal`. `EntityDismountEvent` et `VehicleExitEvent` sont alors tires sans attente (tache sur le runtime du serveur) et ne peuvent plus annuler l'ejection. Le chemin ordinaire (`remove_passenger`, descente du joueur, `eject-passenger` d'un plugin) garde les evenements bloquants et annulables.
- Pourquoi : un plugin qui appelle `remove` sur une entite portant des passagers et qui a un handler `entity-dismount` bloquant se bloquait : l'hote attendait le handler du meme store, occupe par l'appel hote. Paper rend l'evenement non annulable quand le vehicule est retire (`isCancellable() == false`).
- Fichiers : `crates/pumpkin-core/src/entity/mod.rs`, `crates/pumpkin-core/src/world/mod.rs`.
- Test : aucun test unitaire (un `Server` ne se construit pas hors serveur) ; preuve au banc avec un plugin qui retire une porteuse avec passagers et un handler de descente bloquant.
- Proposable upstream : oui.

### Patch 45 : `player.spawn-particles-data`

- Quoi : `player.wit` gagne `spawn-particles-data(data, pos, count, offset, max-speed) -> result<_, string>`, sur le modele de `spawn-particles`. L'hote reutilise `encode_particle_data` du patch 31 ; `Player::spawn_particles_with_data` envoie le paquet `CParticle` au seul joueur.
- Pourquoi : `world.spawn-particle-data` diffuse a tout le monde sans limite de distance ; le moteur de modeles emet par joueur pour respecter la portee de 32 blocs et les reglages Toutes / Reduites / Aucune. Additif.
- Fichiers : `crates/pumpkin-plugin-wit/v0.2/player.wit`, `crates/pumpkin-wasm-host-v0_2/src/player.rs`, `world.rs` (`encode_particle_data` en `pub(crate)`), `crates/pumpkin-core/src/entity/player.rs`.
- Proposable upstream : oui.

### Patch 49 : la bordure se reduit cote serveur

- Quoi : `Worldborder` garde l'instant de depart de la transition (`lerp_start`) et calcule `diameter()` = interpolation lineaire de `old_diameter` vers `new_diameter` sur `speed` ms. Distance a la bordure, `contains`, `clamp_*`, `collision_shape_contains` et donc les degats `outside_border` (patch 19) utilisent ce diametre courant. `set_diameter` part de la taille COURANTE (vanilla `lerpSizeBetween(getSize(), ...)`) et non de la cible precedente. `init_client` (arrivee d'un joueur) envoie `diameter()` en ancienne taille et le temps RESTANT (vanilla `getLerpRemainingTime`) au lieu de la duree complete.
- Pourquoi : avant, le serveur appliquait la taille cible d'un coup alors que le client dessinait la reduction sur 30 s : le joueur entre la cible et la bordure visible prenait des degats sans voir la bordure l'atteindre (Arena-rs, retour de Bastien). Les paquets `set_border_lerp_size` partaient deja correctement.
- Fichiers : `crates/pumpkin-core/src/world/border.rs` (`diameter`, `diameter_at`, `lerp_remaining_ms`, test `the_diameter_follows_the_lerp_instead_of_jumping_to_the_target`).
- Limites : `new_diameter` reste la cible pour `/worldborder get`, `get-target-diameter` et les orbes d'experience (inchange). Pas de tick : le diametre est recalcule a la demande. La duree d'avertissement par defaut (300 au lieu de 15 s vanilla) n'est pas touchee.
- Proposable upstream : oui (fidelite vanilla).

### Patch 51 : disparition des mobs a l'identique de vanilla

- Cause : les villageois du lobby disparaissaient. `Mob::remove_when_far_away` valait `as_animal().is_none()` pour tout type sans surcharge, donc `true` pour un villageois alors que vanilla renvoie `false` (`Villager.java:476`).
- Reference vanilla 26.1 : `Mob.checkDespawn` (`Mob.java:690-712`), `removeWhenFarAway` (`Mob.java:678`, `true`) et `requiresCustomPersistence` (`Mob.java:682`, `isPassenger() || isLeashed()`). Surcharges : `Animal` false, `AbstractGolem` false, `Villager` false, `WanderingTrader` false, `Warden` false, `Allay` false, `Raider` (false en raid, sinon `PatrollingMonster`), `PatrollingMonster` (`!patrolling || distSqr > 16384`), `Piglin` (`!isPersistenceRequired()`), `Axolotl`/`AbstractFish` (`!fromBucket && !hasCustomName`), `Cat` / `Ocelot` (`!tame|trusting && tickCount > 2400`), `Chicken` (jockey), `ZombieVillager` (`!converting && xp == 0`), `ZombieHorse`, `CamelHusk`, `AbstractNautilus`, `Hoglin` (`true`). `requiresCustomPersistence` : `Axolotl`/`AbstractFish` `fromBucket`, `EnderMan` bloc porte, `AbstractNautilus` apprivoise, `Raider` en raid.
- Quoi : `check_despawn` appelle la fonction pure `despawn_decision(DespawnInput) -> Despawn { Keep, Remove, ResetIdle }`, branche par branche (Peaceful, persistance, aucun joueur, plus de 128 blocs, tirage 1/800 apres 600 ticks au-dela de 32 blocs, remise a zero de l'inactivite en deca de 32). Le nom personnalise ne retient plus le mob a lui seul (vanilla : l'etiquette pose la persistance, deja le cas). Surcharges ajoutees : villageois, marchand ambulant, warden, golems de neige et de cuivre, axolotl, ocelot, nautile, piglin, passager/laisse (`base_requires_custom_persistence`, aussi pour enderman, poissons, nautiles), raid. `is_allowed_in_peaceful` reprend la liste exacte `notInPeaceful()` de `EntityType.java`.
- WIT : `mob.set-remove-when-far-away(bool)` (persistance = `!remove`, comme CraftBukkit) et `mob.get-remove-when-far-away() -> bool` (`removeWhenFarAway(0)`). `Entity#setPersistent` (sauvegarde avec le chunk) n'est pas concerne.
- Fichiers : `crates/pumpkin-core/src/entity/mob/mod.rs` (decision, tests), `crates/pumpkin-core/src/entity/passive/{villager/mod,wandering_trader,snow_golem,copper_golem,axolotl,ocelot,nautilus,zombie_nautilus,abstract_fish}.rs`, `crates/pumpkin-core/src/entity/mob/{warden,piglin,enderman}.rs`, `crates/pumpkin-plugin-wit/v0.2/world.wit`, `crates/pumpkin-wasm-host-v0_2/src/mob.rs`.
- Proposable upstream : oui (fidelite vanilla).

### Patch 52 : mannequin vanilla pour les plugins (`mannequin.wit`)

- Quoi : nouvelle interface WIT `mannequin` (importee dans le monde v0.2 comme `display`) avec `mannequin-entity` : `from-entity` (none si l'entite n'est pas un mannequin), `get-entity`, `get-profile`, `set-profile(mannequin-profile)`, `set-layers(u8)` (0x7F = toutes), `set-main-hand(hand)` (type `hand` de `common`), `set-immovable(bool)`, `set-description(option<text-component>)` (none = masquee). `id` du profil est un `uuid` (record de `uuid.wit`, comme partout ailleurs). L'hote (`mannequin.rs`) appelle les setters de `MannequinEntity`.
- Codec : `ProfileImpl::serialize` recopie `ResolvableProfile.STREAM_CODEC` vanilla 26.1 : bool `true` + GameProfile (uuid, nom, proprietes `{name, value, signature?}`) si `id` ET `name` sont presents, sinon `false` + nom?, uuid?, proprietes ; puis `PlayerSkin.Patch` (texture?, cape?, elytra?, modele?). Correction : le modele du patch est un booleen (`true` = slim) et non un VarInt.
- Pourquoi : les PNJ « joueur » du lobby Rust (skin signe, ViaBackwards les convertit en joueurs pour 1.21.4 a 1.21.8) ; le mannequin etait invisible aux plugins et le codec n'emettait que la forme partielle.
- Fichiers : `crates/pumpkin-plugin-wit/v0.2/mannequin.wit`, `plugin.wit`, `crates/pumpkin-wasm-host-v0_2/src/mannequin.rs`, `lib.rs`, `crates/pumpkin-protocol/src/codec/data_component.rs`.
- Limites : rendu du profil statique signe non verifie sur un vrai client 26.x ; ViaBackwards 1.21.4 a 1.21.8 non verifie. `set-profile` remet a zero texture, cape, elytra et modele du patch de skin.
- Proposable upstream : oui.

### Patch 53 : degats d'explosion vanilla (`7 * f`, `f = 2 * puissance`)

- Quoi : `get_entity_damage_amount` multipliait par `7 * puissance` au lieu de `7 * f` avec `f = 2 * puissance` (vanilla `ExplosionDamageCalculator.getEntityDamageAmount`). Les degats du combat moderne etaient divises par ~2. Formule extraite dans `vanilla_damage_amount` (pure, testee).
- Chemin 1.8 : `combat_legacy::explosion_damage` utilise deja `8 * radius` avec `radius = 2 * puissance` : pas touche.
- Fichiers : `crates/pumpkin-core/src/world/explosion.rs` (test `damage_amount_matches_vanilla_for_tnt_fireball_and_sheep`).
- Proposable upstream : oui (fidelite vanilla).
### Patch 54 : une teleportation recentre les chunks

- Quoi : `Player::request_teleport` appelle `chunker::update_position` apres avoir pose la position et envoye `CPlayerPosition`. Il couvre `/tp`, `player.teleport` d'un plugin, `teleport_world` (recentrage dans le NOUVEAU monde), respawn, spectate et teleport-to-entity. L'appel est idempotent (sortie si le cylindre est inchange).
- Pourquoi : avant, seul un paquet de mouvement avec delta recentrait la vue (`client_move.rs`). Un joueur qui atterrit et reste immobile gardait watchers, tickets et entites de l'ancienne zone, et ne recevait pas la nouvelle. Vanilla recalcule a chaque teleportation (`ChunkMap.move`).
- Fichiers : `crates/pumpkin-core/src/entity/player.rs` (`request_teleport`) ; test : `tools/pumpkin-tester/src/bot_tests/teleport_recenter.rs` (job GameTest and Bot Harness).
- Limites : `reject_client_move` (rappel a la meme position) ne recentre pas, la position ne change pas.
- Proposable upstream : oui (fidelite vanilla).

### Patch 56 : eclairage des cartes chargees (heightmaps perimees, lumiere uniforme)

- Quoi : (1) `process_loaded_chunk`, branche relight : `recompute_heightmaps_from_blocks` remet les 4 heightmaps a `i16::MIN` (`prime_heightmaps` plafonne son scan a l'ancienne valeur), les recalcule depuis les blocs, puis `snapshot_wg_heightmaps`. Le vanilla derive les sources de ciel des blocs (`ChunkSkyLightSources`), jamais des heightmaps stockees. (2) `LightContainer::light_bytes` : octets d'un conteneur (`Full` tel quel, `Empty(v>0)` en section pleine, `None` seulement pour 0). Utilise par le paquet de lumiere >= 1.18 (avant : tout `Empty` partait dans le masque vide, donc `Empty(15)` = noir), par l'ecriture Anvil et par l'ecriture pump (avant : seuls les `Full` etaient ecrits, `Empty(15)` relu `Empty(0)` avec `isLightOn=1`, noir permanent apres rechargement).
- Pourquoi : carte du lobby (Paper) dont les heightmaps stockees sont fausses (850 chunks sur 1955) : ciel a 15 dans les blocs pleins, lanternes au-dessus du faux sommet sans emission, sections `Empty(15)` envoyees a 0. Diagnostic chiffre : `.efficient-flow/lobby-rs/diag-eclairage.md`.
- Propagation laterale (Pumpkin-MC#2733, gate `visited`) : pas reprise. Le test `loaded_map_with_stale_heightmaps_is_relit_from_real_blocks` (dalle 5x5 au-dessus d'un sol, lumiere 14/13/12 sous le bord puis le centre) passe sans le correctif.
- Fichiers : `crates/pumpkin-world/src/generation/proto_chunk.rs`, `chunk_system/worker_logic.rs`, `chunk/format/mod.rs` (tests `uniform_light_survives_save_and_reload`), `chunk_system/generation.rs` (test de la dalle), `crates/pumpkin-core/src/net/java/chunk_data/light.rs` (test `uniform_light_is_sent_as_a_full_section`).
- Limites : le recalcul des heightmaps (scan des colonnes) s'ajoute au relight des seuls chunks charges sans lumiere ; non chronometre. Une carte deja sauvegardee par une version precedente garde ses `Empty(15)` perdus (relus a 0 avec `isLightOn=1`) : il faut la relancer depuis la carte d'origine.
- Proposable upstream : oui (fidelite vanilla).

### Patch 57 : relight d'un chunk charge, ciel amorce a 0

- Quoi : `worker_logic.rs`, nouvelle fn `reset_light_for_relight` (extraite de la branche relight de `process_loaded_chunk`) : le ciel est remis a `LightContainer::new_empty(0)` au lieu de `new_empty(15)`, meme etat de depart qu'a la generation (`proto_chunk.rs`). `SkyLightPropagator::convert_light` reecrit lui-meme 15 au-dessus du sommet de chaque colonne ; sa descente ecrit 0 au premier bloc opaque puis fait `break`, donc tout ce qui est dessous gardait le 15 de l'amorce (le passage d'arete ne fait que monter les valeurs).
- Pourquoi : staging, toit en beton du dome du lobby : ciel Rust = 15 sous le toit contre 0,8 a 2 en Java, ~385 000 voxels. Mesures : `.efficient-flow/lobby-rs/diag-eclairage.md`, section « Ciel sous le dome (apres v0.1.17) ».
- Tests : `relit_chunk_under_full_opaque_roof_has_no_sky_light` (nouveau, toit plein a y=100) et `loaded_map_with_stale_heightmaps_is_relit_from_real_blocks` (patch 56, adapte) passent maintenant par `reset_light_for_relight`, la fonction exacte de la branche relight ; le test du patch 56 etait vert sans le correctif parce qu'il partait d'un ciel a 0. Les deux echouent sans le correctif.
- Fichiers : `crates/pumpkin-world/src/chunk_system/worker_logic.rs`, `chunk_system/generation.rs` (tests).
- Limites : l'occlusion par la FORME (dalles et escaliers a -1 au lieu de bloquer, `lighting/engine.rs`) n'est pas traitee ; couverte par Pumpkin-MC#3238 (PR ouverte).
- Proposable upstream : oui, meme bug sur upstream/master (`worker_logic.rs`).

### Patch 58 : propagation du ciel entre chunks

- Quoi : `lighting/engine.rs`, `SkyLightPropagator::convert_light` finit par `propagate(cache)` (tout le cache) au lieu de `propagate_with_bounds(...)` sur la fenetre centre +-1 cellule : `visited` etait dimensionne sur cette fenetre et `is_visited` renvoie `true` en dehors, donc la lumiere entree dans un voisin s'arretait a sa 1re cellule. Reprise de Pumpkin-MC#2733 (fermee) : plus de `continue` sur `visited` avant la comparaison de niveaux, et le push ne depend plus de `visited.test_and_set` (`new_level > 1`) ; la terminaison reste assuree par `new_level > neighbor_light` (les niveaux ne font que monter, borne 15). `generation.rs` : `relight_3x3_cache` extrait de `relight_3x3`.
- Pourquoi : staging, 206 349 voxels (1,7 %) ou Rust vaut 0 et Java 2 a 11 sous les grands couverts ; la lumiere de bloc (deja sur tout le cache) est juste a 99,8 %. Mesures : `.efficient-flow/lobby-rs/diag-eclairage.md`, section « Propagation entre chunks (apres v0.1.18) ».
- Tests : `sky_light_propagates_deep_into_covered_neighbour` (dalle a y=100 sur le chunk (-1,0), centre (0,0) ouvert : 14/13/11/4) et `sky_light_dull_pillar_does_not_freeze_neighbour_cells`, par le vrai chemin du relight ; rouges sans le correctif.
- Fichiers : `crates/pumpkin-world/src/lighting/engine.rs`, `chunk_system/generation.rs` (tests).
- Limites : la lumiere ecrite dans un voisin deja `Level` (donc possiblement deja envoye) n'est pas renvoyee au client : `CLightUpdate::from_chunk` existe mais rien ne l'emet (meme lacune pour la lumiere de bloc et les mises a jour runtime, TODO `world/mod.rs`). Non traite ici.
- Proposable upstream : oui, meme defaut sur upstream/master.

### Patch 59 : envoi de la lumiere modifiee aux joueurs

- Quoi : `Cache.light_changed` (rempli par `lighting/storage.rs` quand `set_block_light` / `set_sky_light` ecrit dans un chunk `Level`) est verse dans `Level::mark_light_changed` par `run_generation` ; `World::flush_light_updates` (appele a chaque tick apres `flush_block_updates`) vide `Level::take_light_changed` et diffuse un `CLightUpdate::from_chunk` par `broadcast_to_chunk` (les joueurs dont `watched_section` couvre le chunk), le meme chemin que `CBlockUpdate`. Rien n'est envoye pendant le relight : accumulation puis envoi au tick.
- Pourquoi : le patch 58 ecrit la lumiere au fond des voisins ; pour un voisin `Level` le flag `dirty` ne servait qu'a la persistance. Vanilla : `ChunkHolder.sectionLightChanged` puis `broadcastChanges` -> `ClientboundLightUpdatePacket`.
- Choix : chunk entier et non les masques des seules sections changees (vanilla) : `from_chunk` existe deja, un seul `HashSet` de chunks, pas de masques a tenir ; a affiner si la taille des paquets pese.
- Tests : `light_written_into_loaded_neighbour_is_reported_for_broadcast` (`chunk_system/generation.rs`), rouge sans le correctif.
- Fichiers : `pumpkin-world` (`level.rs`, `chunk_system/{generation_cache,worker_logic,generation}.rs`, `lighting/{storage,runtime}.rs`), `pumpkin-core/src/world/mod.rs`.
- Limites : relight seulement ; les changements en jeu (bloc pose ou casse) ne sont pas diffuses, le client recalcule la lumiere lui-meme (le TODO `world/mod.rs` reste, reformule). Envoi par chunk entier, une fois au chargement du voisin.
- Depend du patch 58 (c'est lui qui rend le trou visible). Meme trou sur upstream/master (TODO `world/mod.rs:1994`).
- Proposable upstream : oui, apres le patch 58.

### Patch 60 : diffusion de l'armure posee par les plugins

- Quoi : les setters d'armure de l'hote v0.2 (`pumpkin-wasm-host-v0_2/src/inventory.rs`) passent par `apply_armor` : ecriture dans l'inventaire, `CSetContainerSlot` au porteur, puis un seul `living_entity.send_equipment_changes` (un paquet groupe pour `set_armor_contents`, donc un seul `CSetEquipment` pour les 4 pieces). `clear_armor`/`clear_all` en profitent.
- Pourquoi : ils ne faisaient que `set_slot` + paquet au porteur ; Pumpkin n'a pas `LivingEntity.detectEquipmentUpdates`, chaque chemin diffuse a la main. Les autres joueurs ne voyaient pas les armures des kits/achats ni les cosmetiques du lobby.
- Choix : meme mecanisme que le clic d'inventaire et `sync_hand_slot` (`send_equipment_changes`, qui cible les joueurs suiveurs, pas le porteur : pas de doublon). Les mains passaient deja par `sync_hand_slot` (main active et main secondaire) : rien a changer. Pas de son d'equipement (`enqueue_equipment_change`), un plugin qui pose un kit ne doit pas le faire sonner.
- Tests : `armor_broadcast_tests` (`inventory.rs`) sur le lot d'equipement et les emplacements ecrits. Pas de harnais `Player` dans le cœur : l'envoi reseau lui-meme n'est pas teste (limite).
- Fichiers : `pumpkin-wasm-host-v0_2/src/inventory.rs`.
- Meme trou sur upstream/master (`inventory.rs:1126` : aucun `send_equipment_changes`).
- Proposable upstream : oui.

### Patch 61 : drop annule par un plugin, emplacement resynchronise

- Quoi : `Player::drop_held_item` (`pumpkin-core/src/entity/player.rs`), appele par `player_action.rs:265/268` (Q, Ctrl+Q) et le chemin Bedrock, appelle `sync_hand_slot(slot tenu, pile intacte)` quand l'evenement est annule, au lieu d'un simple `return`.
- Pourquoi : le client retire l'objet localement en envoyant l'action de drop ; sans resynchronisation il restait invisible jusqu'au prochain rafraichissement. Boussole du lobby, kits Arena et BedWars annulent tous ce drop. Cote serveur l'objet n'est retire qu'apres l'evenement : rien a restaurer.
- Choix : meme mecanisme que le clic d'inventaire refuse (`sync_hand_slot` : `CSetPlayerInventory`, contenus du handler, equipement diffuse). La pile renvoyee au client est relue apres l'evenement (un handler peut avoir remplace l'objet) ; sans annulation, la main est aussi relue apres l'evenement et c'est l'objet reellement tenu qui est jete.
- Limite : le drop depuis l'inventaire ouvert (clic hors fenetre, `THROW`) passe par `InventoryPlayer::drop_item` sans declencher `PlayerDropItemEvent` : il n'est donc pas annulable aujourd'hui (trou distinct, non traite ici).
- Tests : aucun (pas de harnais `Player` ; le test precedent, tautologique, a ete retire). Le patch repose sur la relecture du code et un test en jeu.
- Fichiers : `pumpkin-core/src/entity/player.rs`.
- Meme trou sur upstream/master (`player.rs:6347`, `return` sans resync).
- Proposable upstream : oui.

### Patch 62 : jet depuis un menu ouvert, evenement de drop annulable

- Quoi : `Player::on_slot_click` (`pumpkin-core/src/entity/player.rs`) calcule le jet prevu (`planned_container_throw` : `THROW` d'un emplacement Q = 1 / Ctrl+Q = pile, clic gauche/droit hors fenetre avec un objet au curseur = pile / 1) a partir des copies `clicked_item` et `cursor_item`, puis declenche `PlayerDropItemEvent` (`drop_event_cancelled`, partage avec `drop_held_item`) AVANT de prendre le verrou du screen handler, comme `InventoryClickEvent`. Annule : `cancel_screen()` puis `return` (contenu + curseur resynchronises, rien n'est retire).
- Pourquoi : ces chemins appelaient `drop_item` sans evenement. Declencher l'evenement sous le verrou du screen handler (premiere version) pouvait provoquer un interblocage avec les fonctions hote qui prennent ce verrou (`close_inventory`, `get_cursor_item`...), d'ou ce point de declenchement.
- Dependance : patch 61 (PR #65, meme zone) ; la PR #66 embarque son diff.
- Tests : `container_throw_tests` (decision du jet prevu, rouge si Q/Ctrl+Q sont inverses) et `cancelled_throw_resync_bumps_revision_and_keeps_stack` (`cancel()` demande la resynchronisation). L'appel dans `on_slot_click` lui-meme n'est pas teste (pas de harnais `Player`).
- Ecart avec Paper : un jet annule laisse l'objet en place (coffre, curseur) ; Paper le remet dans l'inventaire du joueur (`addItem`). Le fork fait mieux.
- Limites : jet depuis l'inventaire creatif (`set_creative_slot.rs:59`) et chemin Bedrock sans evenement ; drops de debordement sans evenement ; Ctrl+Q sur un emplacement de resultat (craft) ou une armure maudite : quantite annoncee approximative (un evenement pour la pile prevue, pas un par `drop()` reel) ; le glisser hors fenetre ne jette rien ; course : l'etat de la fenetre peut changer entre la lecture initiale (copies, `slot_takable`) et la prise du verrou, l'evenement annonce alors le jet calcule sur l'etat lu avant ; Ctrl+Q sur un emplacement de resultat : un seul evenement pour une boucle qui peut jeter plusieurs resultats (non corrige).
- Fichiers : `pumpkin-core/src/entity/player.rs`.
- Upstream/master : meme trou (`screen_handler.rs:973-1062`, `drop_item` sans evenement).
- Proposable upstream : oui.

### Patch 63 : hide-entity / show-entity par joueur

- Quoi : `hide-entity` / `show-entity` (`player.wit` v0.2, ajout seul) ; `Player::hide_entity` / `show_entity` (`pumpkin-core/src/entity/player.rs`) inserent / retirent l'uuid dans `hidden_players` (meme ensemble que `hide-player`), puis detruisent l'entite chez le client (`remove_player`) / la re-evaluent (`update_player`). Aucune entree de tab list touchee. `broadcast_to_player` (`entity_tracker.rs`) applique `can_see` a TOUTE entite (decision pure `player_visible_to`, `target: None` pour un non-joueur), donc l'entite cachee n'est pas re-spawnee a la rentree de portee, au changement de chunk ni a la teleportation ; la relecture sous le verrou d'ecriture (patch 30) couvre la course spawn/hide.
- Pourquoi : la poudre du lobby doit cacher les montures 3D (mouton porteur + `item_display`), entites serveur diffusees a tous.
- Nettoyage : l'ensemble vit sur le `Player` observateur, donc libere a sa deconnexion ; pour une entite morte, le plugin appelle `show-entity` (un uuid mort reste sinon dans l'ensemble jusqu'a la deconnexion).
- Passagers : entites suivies a part, a cacher une par une ; cacher le porteur ne cache pas ses passagers (le client garde un passager orphelin a sa derniere position). Non etendu a la pile.
- Evenement : `player-hide-entity-event` reste non declenche (aucun evenement plugin sous verrou).
- Tests : `a_hidden_non_player_entity_is_not_broadcast_until_shown` et `a_hidden_player_is_hidden_by_profile_uuid` exercent `entity_visible_to`, la fonction que `broadcast_to_player` appelle seule ; rouges si un non-joueur ignore `hidden`. Pas de harnais `Player` : `hide_entity` / `show_entity`, `broadcast_to_player` (simple adaptateur) et l'hote ne sont pas testes.
- Joueur vise : `hide_entity` / `show_entity` deleguent a `hide_player` / `show_player` (tab list). Chemin rapide : `Player::has_hidden` (maintenu sous le verrou) evite le verrou de `hidden_players` dans `can_see` quand rien n'est cache.
- Fichiers : `pumpkin-core/src/entity/player.rs`, `pumpkin-core/src/world/entity_tracker.rs`, `pumpkin-plugin-wit/v0.2/player.wit`, `pumpkin-wasm-host-v0_2/src/player.rs`.
- Upstream/master : meme trou (seul l'evenement `PlayerHideEntityEvent` est defini, jamais declenche ; ni `hide_entity` ni WIT).
- Proposable upstream : oui.

### Patch 64 : pas de double creation d'objectif/equipe vers un client

- Quoi : chaque `Player` garde `scoreboard_announced` (`Announced` : noms d'objectifs et d'equipes deja annonces au client). `ScoreboardTarget::send_objective` / `send_team` (`pumpkin-core/src/world/scoreboard.rs`) passent par ce suivi pour les cibles `Player` et `World` (le monde boucle sur ses joueurs) : un `Add` d'objectif deja annonce part en `Update`, un `Create` d'equipe deja annonce part en `Update` + `AddPlayers` ; un `Remove` libere le nom. `Scoreboard::send_to_player` est generique sur `ScoreboardTarget` et utilise les memes envois. Couvre le scoreboard par joueur (`set_scoreboard`, WIT) ET celui du monde.
- Pourquoi : le joueur est dans `world.players` avant `spawn_java_player` (attente du chunk de spawn) ; un plugin lui cree un objectif/une equipe pendant ce temps, puis `send_scoreboard()` renvoie un `Add` pour chaque objectif : le client leve `An objective with the name '...' already exists!` (idem equipes) et kick. Vanilla n'envoie jamais deux fois la creation au meme client.
- Respawn / changement de monde : l'ensemble est sur le `Player`, jamais vide ; le client vanilla garde son scoreboard (niveau connexion) et le fork ne le renvoie pas a ces occasions, donc rien a remettre a zero.
- Tests : `plugin_add_then_send_to_player_sends_one_objective_add`, `plugin_team_then_send_to_player_sends_one_team_create`, `removed_names_can_be_announced_again` (rouges si le suivi est neutralise). `dispatch_objective` / `dispatch_team` (appeles par les `impl` de `Player`) sont testes directement, y compris l'`AddPlayers` apres l'`Update` (`duplicate_team_create_updates_then_re_adds_members`) ; seuls l'envoi final et la boucle de `World` ne sont pas executes (pas de harnais `Player`/`World`).
- Limites : un nom est marque « annonce » meme si un plugin annule l'envoi par `PacketSentEvent` ; les membres absents de la nouvelle definition d'une equipe ne sont pas retires (comme en 26.3, `Update` + `AddPlayers` seulement) ; Bedrock non dedoublonne (paquet different, non concerne par le kick) ; le suivi ne regarde pas les noms d'objectifs d'un scoreboard personnalise remplace (l'ancien objectif reste connu du client, comme avant).
- Fichiers : `pumpkin-core/src/world/scoreboard.rs`, `pumpkin-core/src/entity/player.rs`.
- Upstream/master : meme trou (`send_to_player` renvoie `Mode::Add` pour chaque objectif, `scoreboard.rs:633-637`).
- Proposable upstream : oui.

### Patch 65 : la vue d'un passager suit sa monture

- Quoi : dans `apply_client_move`, la branche `entity.has_vehicle()` appelle `chunker::update_position` avant de rendre la main. Le client d'un passager d'une monture qu'il ne pilote pas n'envoie que `MovePlayer.Rot` ; le serveur deplace le cavalier avec la monture (`position_rider`), mais plus rien ne recentrait `watched_section`, les tickets et l'appariement des entites. L'appel est idempotent (sortie anticipee si le cylindre est inchange).
- Pourquoi : Gaspezia/Backlogs#296 (Moutrun Rust : une fois en selle, les chunks suivants n'arrivent jamais). Vanilla `ServerGamePacketListenerImpl.handleMovePlayer`, branche `isPassenger()`, appelle `getChunkSource().move(player)` a chaque paquet. Couvre aussi wagonnets et toute monture deplacee par le serveur.
- Fichiers : `crates/pumpkin-core/src/entity/player/client_move.rs` ; test : `tools/pumpkin-headless-client-bot/src/bot_tests/rider_recenter.rs` (avant le 2026-12-07 : `tools/pumpkin-tester/...`) (job GameTest and Bot Harness : bot en selle sur un mouton deplace de 8 blocs par tick, il n'envoie que des `Rot` ; rouge sans le correctif, vert avec).
- Proposable upstream : oui (meme trou chez Pumpkin-MC master).

### Patch 66 : un joueur Java deconnecte est libere

- Quoi : deux cycles `Arc` empechaient de liberer un `Player` Java apres sa deconnexion.
  - `Server::add_player` (et `lib.rs` pour Java) range le joueur dans son client (`JavaClient.player`, `ArcSwap<Option<Arc<Player>>>`) alors que le joueur tient ce client (`Arc<ClientPlatform>`). En fin de `serve_java_connection`, apres `server.remove_player(&player)`, `player.client.clear_player()` vide ce champ ; meme appel (`client.clear_player()`) en fin du chemin Bedrock principal (`spawn_bedrock_client_task`). Le sous-client Bedrock le faisait deja (`net/bedrock/mod.rs`, « Break the `Player <-> BedrockClient` Arc cycle unconditionally »).
  - `Server::admit_new_player` donne le joueur a son propre `screen_handler_sync_handler` (`SyncHandler::store_player`), que le joueur possede : `SyncHandler` (`crates/pumpkin-inventory/src/sync_handler.rs`) garde maintenant un `Weak<dyn InventoryPlayer>`, relu par `upgrade` a chaque envoi.
- Pourquoi : aucun `Player` Java n'etait jamais libere. Mesure : environ 1 Mio vivant par connexion (profil de tas jemalloc : `PlayerAdvancement` et ses ~1 200 progres, `Player::new`, `LivingEntity::new`, `Server::add_player`), multiplie par les arenes glibc ; lobby Rust de staging OOMKilled a 512 Mi apres 4 a 5 vagues de bots (Gaspezia/Backlogs#327, `.efficient-flow/recette/lobby-memoire.md`). Casser le premier cycle seul ne suffit pas (mesure : meme pente).
- Fichiers : `crates/pumpkin-core/src/lib.rs`, `crates/pumpkin-inventory/src/sync_handler.rs` ; test : `tools/pumpkin-headless-client-bot/src/bot_tests/player_freed.rs` (job GameTest and Bot Harness : un bot se connecte puis coupe ; le `Weak<Player>` doit mourir).
- Proposable upstream : oui (memes trous sur `upstream/master` @ `6bd0e4949`).

### Patch 67 : le clic gauche (paquet `Attack`) declenche `PlayerInteractEntityEvent`

- Quoi : `JavaClient::handle_attack` (`net/java/play/attack.rs`) ignore d'abord un spectateur (vanilla ; le chemin `Interact` ne l'attaque pas non plus), puis, apres la portee et le controle de cible invalide (kick), declenche `PlayerInteractEntityEvent` (action `Attack`, cible, `sneaking` du joueur) avant l'interrupteur PvP. Apres les gestionnaires : annule, ou action changee, ou PvP coupe = pas d'attaque ; la cible est celle de l'evenement, revalidee (`is_removed()` et cible invalide, sans kick) avant `player.attack`. Meme garde « cible retiree » dans `interact.rs` (apres l'evenement) et dans le chemin Bedrock (`inventory_action.rs`). Cote hote WASM, `apply_wasm_event` de `PlayerInteractEntityEvent` (crates `pumpkin-wasm-host-v0_1` et `-v0_2`) garde la cible : elle ne change que si le plugin renvoie un autre `entity_id` existant, au lieu de reconstruire l'evenement (et de paniquer sur une entite retiree). La WIT ne change pas.
- Pourquoi : Gaspezia/Backlogs#328 (Hall of Fame du lobby Rust : le clic gauche ne change pas la page, seul le droit marche). Depuis 1.21.11 un clic gauche est le paquet `Attack`, plus `Interact(Attack)` ; seul ce dernier chemin declenchait l'evenement. Mesure en staging : bot Mineflayer, `attack` sur l'`interaction` du classement = page inchangee, `interact` = page suivante.
- Fichiers : `crates/pumpkin-core/src/net/java/play/attack.rs` ; test : `tools/pumpkin-headless-client-bot/src/bot_tests/attack_event.rs` (job GameTest and Bot Harness : le bot envoie `SAttack` sur un mouton, un gestionnaire enregistre et annule l'evenement ; rouge sans le correctif : aucun evenement, vert avec).
- Alignement : version relue, corrigee et validee par CodeRabbit de la branche `Gaspezia/pumpkin:feat/attack-interact-event` (commits `35d13a130`, `231553f84`, `3a87bd90e`, `bc58d323d`, base upstream 26.4), portee sur `gaspezia-next` (26.3, deux hotes WASM) ; branche `gaspezia-patch/attack-event-align`.
- Proposable upstream : oui (meme trou chez Pumpkin-MC master tant que `handle_attack` n'emet rien).

### Patch 68 : `add-passenger` des plugins monte de force

- Quoi : `Entity::add_passenger_for_plugin` (`crates/pumpkin-core/src/entity/mod.rs`) appelle `add_passenger_with_force(.., true)` : l'admission `can_add_passenger` (un siege pour un mob) est sautee, les evenements de montee (`EntityMountEvent`, `VehicleEnterEvent`) restent annulables. Si la montee echoue quand meme (evenement annule, deja a bord, laisse non retiree), une ligne `warn` le dit. Les fonctions `add-passenger` des hotes `pumpkin-wasm-host-v0_1` et `pumpkin-wasm-host-v0_2` (`entity.rs`) passent par elle. La WIT ne change pas (retour `()`). Le clic droit d'un joueur sur un mob, la commande `/ride` et `set-vehicle` gardent `add_passenger` (avec admission).
- Pourquoi : Gaspezia/Backlogs#332. Depuis le rebase du 07/12 le fork a l'admission d'amont et l'hote ignorait le booleen. gapi-rs attache a la porteuse (un mouton) les displays de tous les os puis le cavalier : seul le premier passait, le modele etait partiel et `board` fermait la monture (`still_riding` faux). Parite Paper verifiee au bytecode de `paper-26.3.jar` : `CraftEntity.addPassenger` = `Entity.startRiding(vehicle, true, true)` ; avec `force`, `startRiding` saute `canRide` et `canAddPassenger` (les controles de boucle, de niveau et `couldAcceptPassenger` restent).
- Fichiers : `crates/pumpkin-core/src/entity/mod.rs`, `crates/pumpkin-wasm-host-v0_1/src/entity.rs`, `crates/pumpkin-wasm-host-v0_2/src/entity.rs` ; test : `tools/pumpkin-headless-client-bot/src/bot_tests/plugin_passengers.rs` (job GameTest and Bot Harness : un mouton porteur, 3 poules ajoutees par l'entree que les hotes appellent ; rouge sans le correctif, la 2e est refusee ; vert avec).
- Proposable upstream : non en l'etat (la semantique « un plugin force » est un choix du fork).

### Patch 69 : la bordure arrive au client en ticks

- Cause : verifiee au bytecode de `paper-26.3.jar` et de `server-26.4.jar` : `ClientboundSetBorderLerpSizePacket` et `ClientboundInitializeBorderPacket` portent `WorldBorder.getLerpTime()`, soit le nombre de TICKS restant (`MovingBorderExtent.update` retire 1 par tick), et `WorldBorderCommand.setSize` passe ses ticks tels quels a `lerpSizeBetween`. Pumpkin envoyait des millisecondes : une reduction de 30 s durait 25 min a l'ecran, et un joueur arrivant en cours de route recevait 50 fois trop de temps. Meme defaut chez upstream (Pumpkin-MC/Pumpkin#4598, ouverte). Le patch 49 pretendait a tort que les paquets lerp partaient deja correctement.
- Mauvaise approche, abandonnee (revue du 12/12) : convertir les ms en ticks dans `set_diameter`. Le WIT v0.2 (`world.wit`) documente `set-diameter` et `get-target-speed` en TICKS : un plugin qui passait 600 pour 30 s aurait eu 12 ticks. Les fautifs sont les deux conversions en amont.
- Correctif : `Worldborder.speed` est en TICKS partout (paquets, WIT, vanilla). La commande passe `time_in_ticks` tel quel (plus de `* 50`), `set-size-transition` fait `secondes * 20` (hotes v0.1 et v0.2, plus de `* 1000`), `set-diameter` est inchange. Le suivi cote serveur (patch 54) garde l'horloge murale : `TICK_MILLIS` (50) convertit `speed` en duree pour `diameter_at`, et `lerp_remaining_ticks` donne les ticks restants au joueur qui arrive.
- Tests : `a_transition_goes_to_the_client_in_ticks_not_milliseconds` (unitaire) et `bot:border_transition_in_ticks` (un vrai client recoit 600 pour `set_diameter(.., Some(600))`, et le joueur arrive en cours de route recoit les ticks restants).
- Plugins : GArena-rs appelle `get_border().set_size_transition(target, secs)` (secondes, seul appel de bordure avec diametre des modes) : correct avant et apres. Aucun mode n'appelle `set-diameter` ni `get-target-speed`. `get-target-speed` renvoie maintenant des ticks (le WIT) au lieu de millisecondes.
- Un plugin ne peut pas le faire : les paquets de bordure sont construits par l'hote ; envoyer soi-meme les paquets bruts doublerait l'etat serveur.
- Proposable upstream : oui (PR `fix(world)` en cours de preparation, branche `Gaspezia/pumpkin:fix/worldborder-lerp-ticks`, sans le suivi serveur du patch 54).

### Patch 70 : son de bris de la potion jetable

- Cause : vanilla envoie le son comme un evenement de niveau a part (`LevelEvent.SOUND_SPELL_POTION_SPLASH` 1053, `SOUND_INSTANT_POTION_SPLASH` 1054) ; les evenements 2002/2007 ne portent que les particules. L'hote n'envoyait que 2002/2007.
- Correctif : `splash_potion.rs` et `lingering_potion.rs`, `world.sync_world_event(..)` sauf `entity.silent`.
- Test : `bot:splash_potion_break_sound` (un client recoit 2002, 2002, 2007 et exactement un 1053 et un 1054 ; la fiole silencieuse n'envoie que les particules). Rouge sans le correctif : « got level events [2002, 2002, 2007] ».
- Un plugin ne peut pas le faire proprement : le son est un comportement du serveur a l'impact (le plugin ne recoit ni evenement d'impact avec la position exacte, ni la couleur, et devrait rejouer un son different).
- Proposable upstream : oui.

### Patch 71 : `PlayerItemConsumeEvent` a la fin de la consommation, avec `replacement`

- Cause : `use_item.rs` declenchait l'evenement au clic droit, pour TOUT objet en main, environ 32 ticks avant la fin d'une boisson ; il n'y avait ni champ de remplacement ni moyen de le changer. Paper et vanilla le declenchent dans `completeUsingItem`, avec `setReplacement`. Le Java d'Arena fait `setReplacement(null)` pour ne pas laisser de fiole vide (Backlogs#333).
- Correctif : l'evenement part de `LivingEntity::tick` quand le decompte d'utilisation atteint zero, avant les effets ; annule : ni effets, ni objet consomme ; `replacement: Option<ItemStack>` = reste vanilla (`use_remainder`, vide en creatif), un plugin le vide ou le change ; il prend la place du dernier objet, ou va a l'inventaire (puis au sol) s'il en reste. WIT v0.2 : `player-item-consume-event.replacement: option<item-stack>` (champ de record ajoute : les plugins v0.2 sont a recompiler avec gapi-rs). Hote v0.1 : `replacement` absent (reste vanilla).
- Tests : `bot:item_consume_event_at_the_end_with_replacement` (clic droit par paquet `SUseItem` sur une potion : 0 evenement a 5 ticks, 1 a la fin, fiole vide par defaut ; remplacement vide : main vide ; annule : potion intacte).
- Un plugin ne peut pas le faire : le moment de l'evenement est un defaut de l'hote.

### Patch 72 : `server.set-combat-mode` (WIT v0.2)

- Quoi : `server.get-combat-mode() -> combat-mode` et `server.set-combat-mode(combat-mode)`, `combat-mode` = `modern | legacy-1-8`. Semantique : le mode du SERVEUR entier, tous les mondes, change a chaud (attributs de vitesse d'attaque et composants d'epee de chaque joueur en ligne), non persiste ; identique a `/combat`. Initialement `PVP_COMBAT=legacy_1_8` / `[pvp] combat`. Aucune permission (comme `set-difficulty`).
- Test : `bot:combat_mode_switch_live` (la recharge d'attaque d'un joueur en ligne disparait en 1.8 et revient en moderne). Limite : l'appel WIT lui-meme passe par la meme fonction `Server::set_combat_mode` ; l'enveloppe de l'hote est triviale et n'est pas executee par un composant WASM dans le banc.
- Un plugin ne peut pas le faire : le mode de combat est un etat de l'hote (formules de degats, recul, composants d'epee envoyes aux clients).

### Patch 73 : changer d'emplacement interrompt la consommation

- Cause : verifiee au bytecode de `paper-26.3.jar` (`javap -c`, `LivingEntity.updatingUsingItem`) : si le joueur utilise un objet, vanilla compare l'objet de la main utilisee a `useItem` avec `ItemStack.isSameItem` (meme type d'objet) ; s'il differe, `stopUsingItem()`, sinon `useItem` prend la pile de la main. Pumpkin ne verifiait rien : a la fin du decompte, le repli `active_hand` de `LivingEntity::tick` decrementait l'objet tenu a ce moment (laine, epee, case vide) et appliquait les effets de l'objet memorise. Resultat dans tous les modes : potions et pommes d'or infinies, une unite de l'objet du nouvel emplacement perdue, `PlayerItemConsumeEvent` declenche pour un objet qui n'est plus en main.
- Correctif : `LivingEntity::stop_using_item_if_hand_changed` (`crates/pumpkin-core/src/entity/living.rs`), appelee a chaque tick avant le decompte d'utilisation : si l'objet de la main active n'a plus le type de `item_in_use`, `clear_active_hand()` (ni evenement, ni effet, ni objet consomme) ; sinon `item_in_use` suit la pile de la main (vanilla). Limite aux joueurs : les mobs posent leur main active depuis leurs propres buts d'equipement.
- Test : `bot:consume_stops_on_slot_change` (`arena_recette.rs`) : un vrai client boit une potion (`SUseItem`), envoie `SSetHeldItem` vers un emplacement de 10 laines en gardant l'utilisation, puis 60 ticks : aucun evenement, aucun effet de vitesse, utilisation arretee, potion intacte, laine a 10. Rouge sans le correctif, vert avec.
- Un plugin ne peut pas le faire proprement : l'etat d'utilisation est interne a l'hote.
- Proposable upstream : oui. Upstream `master` @ `ea2340347` a le meme defaut (meme repli `active_hand`, aucune comparaison de la main avec l'objet en cours d'utilisation, `handle_set_held_item` ne l'interrompt pas).

### Patch 74 : changer d'emplacement arrete l'utilisation de la main principale

- Cause : verifiee au bytecode de `paper-26.3.jar` (`javap -c`, `ServerGamePacketListenerImpl.handleSetCarriedItem`) : une fois `PlayerItemHeldEvent` non annule, si le slot choisi differe du slot courant ET `getUsedItemHand() == MAIN_HAND`, vanilla appelle `stopUsingItem()` AVANT de mettre a jour le slot, quel que soit l'objet du nouveau slot. Le patch 73 ne compare que le type de l'objet (`isSameItem`) : une potion contre une autre potion passait et la consommation se poursuivait sur la nouvelle pile.
- Correctif : `handle_set_held_item` (`crates/pumpkin-core/src/net/java/play/set_held_item.rs`), apres l'evenement et avant `set_selected_slot` : si `slot != previous_slot` et `active_hand == Some(Hand::Right)`, `living_entity.clear_active_hand()`. La verification du patch 73 reste pour les autres chemins (objet change par un plugin, lache, etc.).
- Test : `bot:consume_stops_on_slot_change_to_other_potion` (`arena_recette.rs`) : un vrai client boit une potion (`SUseItem`), envoie `SSetHeldItem` vers un slot contenant une autre potion en gardant l'utilisation, puis 60 ticks : aucun evenement, aucun effet, utilisation arretee, les deux potions intactes. Rouge sans le correctif (1 evenement de consommation), vert avec.
- Proposable upstream : oui. `master` @ `55df667f5` a le meme `handle_set_held_item`, sans interruption.

### Patch 75 : spectateur vers survie sur place reprend ses tickets de chunks

- Cause : un spectateur ne tient aucun ticket de chunk (regle `spectators_generate_chunks` a faux, comme vanilla). Repasser en survie sans bouger ne change pas la section surveillee : `chunker::update_position` sortait tout de suite et rien d'autre ne l'appelait, donc ni ticket ni chunk. Cas d'arene : teleport en spectateur dans une zone non chargee, puis survie sur place, le client ne recoit jamais le chunk ou il se tient.
- Correctif : `Player::set_gamemode` rappelle `chunker::update_position` quand le statut spectateur change ; `update_position` ne sort tot que si la section ET l'etat des tickets (tenus ou non) sont inchanges.
- Test : `bot:far_spectator_gets_no_chunks_of_unloaded_zone`, `bot:spectator_back_to_survival_gets_chunks`, `bot:spectator_to_survival_in_place_gets_chunks` (`spectator_chunks.rs`, un vrai client qui accuse chaque lot et chaque teleport). Rouge sans le correctif (« the client never received the chunk it stands in »), vert avec. Se lance seul avec `BOT_TEST=spectator_chunks`.
- Proposable upstream : a verifier (`git grep` sur upstream `master`) avant de l'ecrire.

### Patch 77 : la baisse de nourriture de `HungerManager::tick` passe par les evenements

- Cause : `HungerManager::tick` convertit l'epuisement en saturation puis en nourriture, et ajoute lui-meme l'epuisement de la regeneration, sans evenement. `FoodLevelChangeEvent` ne partait que de `Player::set_food_level` (appels de plugin), `EntityExhaustionEvent` que de `Player::add_exhaustion`. Paper (`FoodData.tick`, verifie au bytecode de `paper-26.3.jar`) appelle `CraftEventFactory.callFoodLevelChangeEvent` avant chaque baisse de `foodLevel` (annule : le niveau reste, l'epuisement est quand meme decompte ; nouvelle valeur du plugin appliquee) et `causeFoodExhaustion` (donc `EntityExhaustionEvent`, raison REGEN) pour la regeneration.
- Correctif : `Player::fire_food_level_change_event` et `Player::fire_exhaustion_event` (partages avec `set_food_level` et `add_exhaustion`) ; `HungerManager::tick` et `tick_legacy` les appellent avant de stocker un niveau plus bas et avant d'ajouter l'epuisement de la regeneration. `legacy_step` ne replie plus les 3.0 de la regeneration dans l'epuisement (champ `regen_cost`, ajoute par l'appelant via l'evenement). Les evenements partent dans le tick du joueur, sans verrou d'inventaire ni appel hote.
- L'effet `hunger` (`effect/hunger.rs`) passait deja par `Player::add_exhaustion` : rien a corriger. La saturation ne declenche aucun evenement (comme Paper).
- Test : `bot:hunger_events_regeneration_modern` et `_legacy` (`hunger_events.rs`, un vrai client, `server.tick()`) : un joueur blesse a 20 de nourriture et 0 de saturation regenere ; sans plugin il perd de la nourriture et l'evenement part ; un plugin qui annule `FoodLevelChangeEvent` le laisse a 20 pendant qu'il regenere ; un plugin qui annule `EntityExhaustionEvent` ne lui laisse aucun epuisement. Rouge sans le correctif (aucun evenement de nourriture), vert avec. Se lance seul avec `BOT_TEST=hunger_events`.
- Proposable upstream : oui. `master` @ `3611ee043` a le meme trou (`HungerManager::tick` sans evenement, evenements seulement dans `Player::add_exhaustion` et `set_food_level`).

### Patch 78 : un joueur en transit entre deux mondes reste trouvable

- Cause : `Player::teleport_world` retire le joueur de la liste de l'ancien monde puis l'ajoute a celle du nouveau ; entre les deux, il n'est dans aucune liste, et `Server::get_player_by_uuid`, `get_player_by_name` et `get_all_players` parcourent ces listes monde par monde. Toute recherche de plugin dans cette fenetre echoue sans message. Paper ne perd jamais un joueur en ligne. Identique dans `upstream/master`.
- Correctif : `Server::enter_transit` inscrit le joueur dans un registre avant le retrait ; la garde `TransitGuard` le retire apres l'ajout, et aussi sur retour anticipe (`remove_player` sans resultat) ou panique. Les recherches consultent le registre apres les mondes, relisent si un transfert a commence ou fini pendant la lecture (compteur d'epoque), et `get_all_players` dedoublonne par uuid ; `get_player_count` s'appuie dessus. Les appels hote sur le `Arc<Player>` obtenu (inventaire, message, son) agissent sur le handle, sans recherche : verifie sans panique.
- Test : `bot:player_lookup_transit` (`player_lookup_transit.rs`, un vrai client, `teleport_world` aller-retour 100 fois, 2 threads qui cherchent le joueur par uuid, nom et liste en boucle et appellent inventaire, message et son). Rouge sans le garde (6354 recherches perdues, 2094 comptes faux), vert avec. Se lance seul avec `BOT_TEST=player_lookup_transit`.
- Proposable upstream : oui.

### Patch 79 : une cle de monde par monde

- Cause : `PlayerSpawnData` ecrivait `dimension.minecraft_name` a la fois comme type de dimension et comme nom de monde. Les mondes crees par un plugin (`Server::create_world`) partagent le type du monde par defaut et etaient donc annonces `minecraft:overworld` comme lui : le client vanilla ne reconstruit son monde (cache de chunks, graphe d'occlusion) que si la cle change (`handleRespawn`). Pour un chunk present dans les deux mondes (celui du spawn), il enregistre alors un retrait puis un ajout ; si les deux tombent entre deux rendus, le client 26.2 applique l'ajout puis le retrait et le chunk reste non charge pour l'affichage (corrige en 26.3). Vanilla et Paper donnent une cle a chaque monde (Paper : `minecraft:<nom en minuscules>`). Le double envoi du chunk central, d'abord soupconne, ne coute que de la bande passante : un chunk recu deux fois est mis a jour sur place par le client.
- Correctif : `PlayerSpawnData` garde le type de dimension tel quel et porte un nom de monde optionnel (`with_world_name`, ecrit par `write_packet_data`, `CLogin` et `CRespawn` pour 1.16 et plus, lu au retour). `World::world_key` est fixee a l'entree du monde dans le serveur : le premier monde d'une dimension garde le nom de la dimension, les suivants `minecraft:<dernier segment du nom de niveau, en minuscules>` (`void/LoupDesBles` donne `minecraft:loupdesbles`), unique parmi les mondes existants, et ne bouge plus si un monde est decharge. Les trois emplacements qui construisent un `PlayerSpawnData` (`spawn_java_player`, reapparition, `teleport_world`) l'appellent ; `CLogin` ajoute les cles des mondes a sa liste. Les autres paquets qui portent un NOM de monde l'emploient aussi : `CPlayerSpawnPosition` du point d'apparition du monde (connexion et reapparition), la derniere mort envoyee dans `PlayerSpawnData`, et la cible d'une pierre aimantee (`LodestoneTarget`, comparee a la cle du monde dans `Player::tick`). Le point d'apparition personnel (lit, ancre) garde le nom de la dimension : le serveur reapparait dans le premier monde de cette dimension, dont la cle est ce nom. Avant 1.16 le paquet n'a pas de nom de monde : rien ne change. Aucune comparaison serveur sur `dimension.minecraft_name` n'est touchee (portails, commandes, Bedrock).
- Ordre dans `Player::teleport_world` : retrait de l'ancien monde (garde de transit du patch 78), `unload_watched_chunks`, `change_world_chunks`, `set_world`, `CRespawn`, PUIS inscription dans la liste des joueurs du nouveau monde et fin du transit. Avant, le joueur etait liste avant le `CRespawn` : le suivi d'entites du nouveau monde pouvait lui envoyer l'apparition d'un autre joueur (chunk deja « pret » dans l'ancien envoi), que `seen_by` retenait ; le `CRespawn` suivait, le client recreait son monde (nouvelle cle) et perdait cette entite sans que le serveur la renvoie. Le suivi et la mise en paires ne parcourent que la liste du monde : rien ne part avant l'inscription.
- Etat du tick : `TickRateManager::update_joining_player` est renvoye apres un changement de monde (`teleport_world` et reapparition entre mondes), le client gardant cet etat dans le monde qu'il vient de reconstruire.
- Test : `bot:world_key_own_per_world_two_players` (`world_key.rs`, deux vrais clients A et B qui changent de monde presque en meme temps, 12 allers-retours entre `void` et `void/WorldKeyTest`) : chaque `CRespawn` annonce la cle du monde d'arrivee, et chaque client connait l'autre joueur apres son dernier `CRespawn` (apparition recue apres, sans retrait). Se lance seul avec `BOT_TEST=world_key`. Tests `pumpkin-protocol` `player_spawn_data` (ecriture et relecture en 1.16.2, 1.20.2 et 26.2).
- Proposable upstream : oui.

### Patch 80 : la chute n'est plus annulee par les blocs voisins

- Cause : `LivingEntity::should_prevent_fall_damage_in_area` annulait la chute s'il y avait une echelle, une toile, un slime ou de la neige poudreuse dans le carre de 3x3 sous l'entite, a n'importe quelle distance de chute (cf. `FIXME` du code). Sur Pluton, 27 % des cases d'atterrissage a 15 blocs du centre touchent un slime : des chutes d'une dizaine de blocs sans degat. Vanilla 26.4 n'a pas cette regle : `Entity.onInsideBlock` remet la distance a zero quand l'entite est dans un bloc de `#minecraft:fall_damage_resetting` (`#climbable`, buisson de baies, toile), et `ServerPlayer.fallDamageResettingHack` (appele par `updateFallDistanceAndCheckFallDamageForClientControlledEntity` quand le deplacement descend) le fait pour tout bloc que le trajet du paquet traverse (`BlockGetter.forEachBlockIntersectedBetween`, puis la forme `getEntityInsideCollisionShape` coupee par le segment). Le slime n'agit que sous `SlimeBlock.fallOn` (atterrissage ; accroupi, `Block.fallOn` normal), la neige poudreuse que par `PowderSnowBlock.fallOn` (aucun degat), le foin par `Block.fallOn` reduit. Le tag ne contient ni slime ni neige poudreuse.
- Correctif : `should_prevent_fall_damage_in_area` et sa liste de blocs sont retires. `Player::reset_fall_distance_along_move` reprend `fallDamageResettingHack` (blocs du balayage de la boite entre l'ancienne et la nouvelle position, forme interieure coupee par le segment, via `for_each_block_intersected_between` du `ghast_move_control`) avant `LivingEntity::fall` pour un deplacement vers le bas ; `Entity::tick_block_collisions` remet la distance a zero pour les autres entites dans un bloc du tag (`onInsideBlock`). Les `on_landed_upon` de la neige poudreuse et du foin existaient deja ; celui du slime est complete : un joueur accroupi prend les degats de `Block.fallOn` (avant, aucun degat dans les deux cas, ce que la regle de zone cachait).
- Tests : GameTests `fall_damage_beside_cushioning_blocks` (chute de 10 blocs a cote d'un slime, d'une echelle, d'une toile, de neige poudreuse : degats) et `fall_damage_cushioning_blocks` (sur un slime, sur de la neige poudreuse, a travers une toile et une echelle par le dernier paquet, dans l'eau : aucun degat ; sur du foin : reduit ; sur un slime en etant accroupi : degats), joueur simule, un client_move par paquet.
- Proposable upstream : oui (`upstream/master` @ `5eba7783a` garde la regle, `living.rs:2137`, sans slime).

### Patch 81 : un bouclier leve bloque les coups au corps a corps

- Cause : `LivingEntity::apply_item_blocking` ne calculait l'angle du coup que si `position` etait `Some`, et prenait 180 degres sinon. Les attaques de joueur (`Player::attack`, `attack_legacy`, lance) et de mob (`Mob::try_attack`, `charge_attack`) passent `position: None` : l'angle etait toujours hors de l'arc du bouclier, aucun coup n'etait bloque. Seuls les tirs (la fleche et le trident passent `hit_pos`) et le ravageur (`mob_pos`) l'etaient. Vanilla `DamageSource.getSourcePosition` prend la position explicite, sinon celle de l'entite DIRECTE.
- Correctif : `source_pos = position.or_else(|| source.map(|src| src.get_entity().pos.load()))`, comme `5b4e8f242` d'upstream (seules ces lignes ; le reste de ce commit, la refonte du ravageur, n'est pas reporte). `source` est bien l'entite directe chez tous les appelants : le joueur ou le mob pour un coup, la fleche ou le trident pour un tir (le tireur n'est que `cause`). Le blocage a l'epee du mode `legacy_1_8` ne passe pas par cette fonction (`is_blocking_with_sword`, le stack en cours d'usage n'a pas `blocks_attacks`) : inchange.
- Test : GameTest `shield_blocks_melee_from_front` (`shield_blocking.rs`, deux joueurs simules qui frappent par `Player::attack` un joueur au bouclier leve, puis deux fleches reelles) : coup de face bloque, coup de dos subi, fleche de face bloquee, fleche de dos subie. Rouge sans le correctif (coup de face non bloque).
- Suite (`Gaspezia/Backlogs#367`) : `preview_final_damage`, qui remplit `final_damage` des evenements de degats, ne comptait pas le blocage ; les modes (GArena, GBedWars) decident de la mort avec cette valeur avant l'application reelle, donc un joueur qui bloquait un coup mortel etait tue a tort (epee 1.8 : vie 4, coup 5, annonce 5, reel 3). `apply_item_blocking` est coupe en `item_blocking_amount` (calcul pur : angle, `blocks_attacks`, contournement, fleche perforante, montant) et en effets (son, statistique, durabilite, recharge, `clear_active_hand`), que l'apercu n'appelle pas. L'apercu suit l'ordre du chemin reel : bouclier, casque, fenetre de 10 ticks, blocage a l'epee 1.8 (`is_legacy`, `is_blocking_with_sword`, `!BYPASSES_ARMOR`), armure, absorption. Les autres lecteurs de `final_damage` (hotes WASM v0.1 et v0.2) ne font que la transmettre ; GArena-rs et GBedWars-rs (`origin/dev`) lisent `final_damage` sans compenser le blocage, GSheepWars-rs ne lit que `damage`.
- Test : GameTest `blocking_in_final_damage_preview` (apercu egal a la vie reellement perdue par `damage_with_context` : bouclier de face 0, de dos 5, sans blocage 5, epee 1.8 vie 4 coup 5 donne 3, avec armure 15 coup 8 donne 1,8 contre 3,2 sans blocage ; l'apercu ne change ni l'etat du bouclier ni le delai d'invulnerabilite). Rouge sans le correctif (`shield, front: preview 5, lost 5, expected 0 and 0`).
- Suites de la relecture : (1) une explosion que le bouclier prend en entier pousse toujours (vanilla ignore le retour de `hurtServer`) : un marqueur propre au fil d'execution (`FULLY_BLOCKED_VICTIM`, `living.rs`), efface par `damage_entities` juste avant le coup (`clear_fully_blocked`) et pose avec l'identifiant de la victime quand le blocage prend tout, est relu juste apres (`was_fully_blocked`) pour ne pas compter ce `false` comme un refus ; pas de champ partage sur l'entite, a cause de deux coups simultanes ; une annulation par un plugin garde le comportement du patch 15 (pas de recul), sans changer la signature publique. (2) `combat_legacy::block_reduced(0)` vaut 0 et non 0,5 (explosion alliee a 0 degat). (3) `fire_damage_ignored` (regle `fire_damage` et Resistance au feu) est commun au vrai coup et a l'apercu : lave 4 avec Resistance au feu donne `final_damage` 0. Tests : GameTests `tnt_blocked_by_shield_still_pushes` (TNT a 2 blocs de face, bouclier leve : 0 degat, recul), `tnt_cancelled_damage_does_not_push` (evenement annule : aucun recul), et dans `blocking_in_final_damage_preview` le coup a 0 contre l'epee 1.8 et la lave avec Resistance au feu. Laisses de cote : fenetre de 10 ticks apres un blocage total, gel x5, Protection 1.8, Breche.
- Proposable upstream : non (deja corrige dans `5b4e8f242`).

### Patch 82 : une pose annulee renvoie aussi le bloc voisin

- Symptome : un bloc fantome chez le joueur qui a pose (Gaspezia/Backlogs#374), quand la pose est annulee par un plugin : le client garde le bloc qu'il a prevu au voisin du bloc clique tant qu'il n'a pas recu son etat.
- Cause : sur annulation (`PlayerInteractEvent`, `BlockCanBuildEvent`, `BlockPlaceEvent`), le fork ne renvoyait que le bloc clique (Interact) ou rien (pose annulee) ; `ServerGamePacketListenerImpl.handleUseItemOn` de vanilla renvoie le bloc clique ET celui de `pos.relative(face)`, avant l'acquittement. Identique dans `upstream/master`.
- Pas d'acquittement d'un client non charge : le bytecode 26.3 de `handleUseItemOn` fait `hasClientLoaded()` a l'offset 13 puis `return` a l'offset 19, AVANT `ackBlockChangesUpTo` a l'offset 25 ; `handleUseItem` fait de meme. Acquitter avant ce `return` serait donc un ecart avec vanilla, et n'est pas fait. Piste eventuelle, non observee en jeu : un appel a `set_client_loaded(false)` sans equivalent vanilla.
- Correctif : nouveau `JavaClient::resync_use_item_on` (bloc clique puis voisin dans la direction de la face), appele sur l'annulation de `PlayerInteractEvent` (spectateur compris) et quand `place_block` rend `Ok(None)` (`BlockCanBuildEvent` ou `BlockPlaceEvent` annule, ou emplacement non constructible). L'acquittement part au debut du tick suivant, apres ces paquets.
- Fichiers : `crates/pumpkin-core/src/net/java/play/use_item_on.rs` ; test : `tools/pumpkin-headless-client-bot/src/bot_tests/pose_ack.rs`.
- Tests : `bot:pose_cancelled_resends_neighbour` (un plugin annule `PlayerInteractEvent`, puis `BlockCanBuildEvent`, puis `BlockPlaceEvent` : le client recoit le bloc clique et le voisin, tous deux avant l'acquittement). Rouge sans le correctif, vert avec. Se lance avec `BOT_TEST=pose_ack`.
- Proposable upstream : oui.

### Patch 83 : une entite retiree n'est plus renvoyee a un joueur

- Symptome : une entite retiree par un plugin reste affichee chez un seul joueur, pour toujours (une bombe de la frappe aerienne de l'Arena, `Gaspezia/Backlogs#373`).
- Cause : `TrackedEntity::broadcast_removed` vide `seen_by` apres que l'entite a quitte `entity_map`, mais `update_all` travaille sur un instantane d'`Arc<TrackedEntity>` et `update_player_in_view` n'avait aucun garde « entite retiree » : si le retrait (tache planifiee d'un plugin, hors du tick du monde) tombait entre l'instantane et l'appel, le joueur etait reinsere dans `seen_by` et `add_pairing` envoyait un spawn APRES le `CRemoveEntities`. Le `TrackedEntity` n'etant plus dans `entity_map`, plus aucun `remove_player` ne l'atteignait. Meme fenetre si le joueur etait insere juste avant le retrait mais que le spawn partait apres l'envoi du retrait.
- Correctif : `TrackedEntity.removed` (`AtomicBool`), pose par `broadcast_removed` DANS le verrou d'ecriture de `seen_by`, avant le `take`, et lu dans ce meme verrou avant toute insertion d'un joueur (`update_player_in_view`, point de passage unique de `update_player`, `update_players`, `update_players_from_snapshots`, `show_player` / `show_entity`, `retrack_players`, `repair_respawned_player`, `pair_new_player_with_tracked_entities`, `update_player_chunks`, `update_entity_position`, `add_entity`). Les compteurs `bedrock_watchers` sont maintenant mis a jour dans ce verrou. Si le retrait tombe entre l'insertion et la fin de `add_pairing`, `remove_pairing` renvoie un `CRemoveEntities` apres le spawn. `respawn_entity` et `teleport_world` retirent l'ancien `TrackedEntity` (drapeau pose) puis en creent un neuf par `add_entity` : inchange.
- Fichiers : `crates/pumpkin-core/src/world/entity_tracker.rs` ; test : GameTest `pumpkin:tracker_no_spawn_after_removal` (`crates/pumpkin-core/src/server/builtin_test_functions/tracker_removed_entity.rs`) : apres `remove_entity`, `update_player`, `update_players` et `update_players_from_snapshots` (instantane pris avant le retrait, avec et sans changement de chunk) sur l'`Arc` conserve ne rajoutent aucun joueur a `seen_by`. Rouge sans le correctif (commit de test seul).
- Proposable upstream : non, deja corrige en amont par `9dccd4ad4` (Pumpkin-MC#4924, 13/12) ; a retirer a la prochaine synchronisation du fork (Gaspezia/Backlogs#329), en gardant le GameTest `tracker_no_spawn_after_removal`.

### Patch 84 : le piétinement de la terre labouree tire `EntityChangeBlockEvent`

- Cause : `FarmlandBlock::on_landed_upon` remplacait la terre labouree par de la terre (`DIRT`) sans aucun evenement plugin : un mode ne pouvait pas proteger ses cultures du joueur qui retombe dessus (Gaspezia/Backlogs#377, GMoutrun). Aucun `MoistureChangeEvent` ne couvre ce chemin (il ne couvre que l'humidite).
- Correctif : apres les conditions existantes (seuil de chute, protection de spawn pour un joueur, `mob_griefing` pour une autre entite, taille > 0,512), `World::cancelled_by_plugin` tire `EntityChangeBlockEvent` (entite qui atterrit, position du bloc, `minecraft:dirt`), comme `falling.rs` et `pick_up_block.rs`. Annule : la terre reste labouree. Les degats de chute sont subis dans tous les cas (`cause_fall_damage` reste apres le test).
- Reference Paper : `paper-server/patches/sources/net/minecraft/world/level/block/FarmlandBlock.java.patch` (PaperMC/Paper, branche `main`, hunk `@@ -89,32 +_,57 @@`, lignes 23-53 du patch, methode `fallOn`) : meme garde que vanilla, puis une interaction `PlayerInteractEvent` `Action.PHYSICAL` pour un joueur (ou `EntityInteractEvent` pour une autre entite), puis `CraftEventFactory.callEntityChangeBlockEvent(entity, pos, baseBlock)` ; l'annulation de l'un ou de l'autre garde la terre labouree. Paper deplace aussi `super.fallOn` en tete pour que les evenements n'influent pas sur les degats : ici `cause_fall_damage` suit deja le test.
- Non repris : l'interaction PHYSICAL de Paper. Le WIT v0.2 n'a pas d'action PHYSICAL (`interact-action` : `left-click-block`, `left-click-air`, `right-click-air`, `right-click-block`), ni d'equivalent de `EntityInteractEvent`. Seul `EntityChangeBlockEvent`, annulable, existe deja. Non repris non plus : `BlockFadeEvent` de `turnToBaseBlock` (chemin du tick aleatoire, sans entite).
- Test : GameTests `farmland_kept_when_trample_cancelled` (joueur simule qui tombe de 10 blocs sur de la terre labouree, gestionnaire qui annule `EntityChangeBlockEvent` de ce joueur : elle reste labouree) et `farmland_trampled_without_handler` (sans gestionnaire : `DIRT`, comportement inchange), `farmland_trample.rs`. Rouge sans le correctif (commit de test seul).
- Proposable upstream : oui (`upstream/master` @ `a28e910fb` : `farmland.rs` sans evenement ; aucune PR ni issue amont sur ce sujet, seule #4920 touche `farmland.rs` pour l'entite soulevee). Conflit trivial attendu dans le tableau avec les entrees 82 (Gaspezia/pumpkin#93) et 83 (#94) tant qu'elles ne sont pas fusionnees.

### Patch 85 : un coup bloque en entier ouvre la fenetre d'invulnerabilite

- Cause : `damage_with_context` retournait `false` des que le bouclier prenait tout (`amount <= 0` apres `apply_item_blocking`), avant le test de delai : `hurt_cooldown` et `last_damage_taken` restaient intacts. Vanilla 26.3 `LivingEntity.hurtServer` n'a pas ce retour : le degat restant (0) passe par le test `damageCooldownTime > 10` ; hors fenetre, `lastHurt = 0`, `damageCooldownTime = 20`, `actuallyHurt(0)`, `hurtDuration = hurtTime = 10` (offsets 240-272 du bytecode) ; dans une fenetre, `0 <= lastHurt` retourne `false` sans rien changer.
- Correctif : dans la branche du blocage total, meme condition que le test de delai (`hurt_cooldown > 10` et pas `BYPASSES_COOLDOWN`) ; sinon `hurt_cooldown = 20` et `last_damage_taken = 0`. Le retour, le son, le marqueur `FULLY_BLOCKED_VICTIM` et l'avancement restent. Le blocage a l'epee de `legacy_1_8` n'y passe pas (`apply_item_blocking` rend 0, pas de `blocks_attacks`) : inchange.
- Non repris : `resolveMobResponsibleForDamage` (derniere cible du mob) et `hurtTime` sur un coup bloque en entier.
- Test : GameTest `shield_block_opens_invulnerability_window` (`shield_blocking.rs`) : coup de face bloque, `hurt_cooldown` 20 et `last_damage_taken` 0, puis coup de dos dans la fenetre : subi en entier. Rouge sans le correctif (`hurt_cooldown` 0).
- Proposable upstream : oui (`upstream/master` garde le meme retour anticipe, `living.rs` ~4895).

### Patch 86 : en 1.8, un coup de projectile a 0 degat touche un joueur

- Cause : `Player::damage_with_context` retourne `false` sur `amount == 0.0` (amont `87f8822ac`, Pumpkin-MC#4604), meme en `legacy_1_8` : plus de recul ni d'accroche pour la boule de neige, l'oeuf, la perle et la canne 1.8 (patch 37).
- Correctif : le filtre laisse passer un degat a 0 si le combat est en `legacy_1_8` ET si le type de degat est un projectile (`minecraft:is_projectile`). Tout le reste reste refuse, comme Paper 26.2 `LivingEntity.hurtServer` sur un `ServerPlayer` (mesure). En paisible, un degat qui suit la difficulte retourne `false`.
- Test : GameTests `zero_damage_projectiles_push_a_player` (moderne : pas de recul ; 1.8 : recul ; splash de degats arrondi a 0 : rien dans les deux modes), `legacy_rod_hooks_a_player`, `refused_hits_on_a_player`, `zero_damage_hits.rs`.

### Patch 87 : les projectiles traversent une entite taguee `gaspezia.no_projectile`

- Cause : aucun moyen pour un plugin de rendre une entite intraversable par les projectiles (`projectile-hit` n'est emis que par la fleche et le trident, et son `cancelled` est ignore).
- Correctif : `EntityBase::can_be_hit_by_projectile` ecarte une entite taguee (`NO_PROJECTILE_TAG`) ; meme garde sur les objets que la canne peut accrocher. Pose par le plugin avec `add-scoreboard-tag`, WIT inchange. Sans le tag, rien ne change. Les effets de zone (explosion, potion jetable) touchent toujours l'entite.
- Test : GameTest `projectiles_ignore_tagged_entity` (fleche, trident, boule de neige, oeuf, perle, boules de feu, canne ; avec et sans tag), `projectile_tags.rs`. Rouge sans le correctif.

### Patch 88 : recul d'explosion dans le paquet d'explosion

- Cause : le recul partait en vitesse absolue calculee sur la copie serveur (deux paquets `SetEntityMotion`), qui remplacait l'elan du client.
- Correctif : `damage_entities` collecte la poussee de chaque joueur Java a portee (64 blocs), l'ajoute a la vitesse serveur sans l'envoyer (`push_by`), et `run_explosion` la met dans `CExplosion`. Un coup qui blesse marque le joueur (`sync_velocity`) : la vitesse absolue part aussi en fin de tick, comme Paper (`hurtMarked`, mesure 13 a 35 ms apres le paquet d'explosion). Un coup qui ne marque pas (degats partiels ou refuses dans la fenetre d'invulnerabilite) n'envoie que l'impulsion. Combat moderne et `legacy_1_8`. `PlayerVelocityEvent` reste tire : annule, pas de poussee ; modifie, la vitesse du plugin part a la place. Bedrock et hors portee : inchange. `EntityKnockbackEvent` inchange.
- Ecart restant avec Paper : en combat moderne, un coup refuse dans la fenetre d'invulnerabilite annule aussi la poussee ; Paper ne la saute que si un plugin annule le degat.
- Test : bot `explosion_knockback` (vrai client, TNT amorcee a 2 blocs, `server.tick()`), modes moderne et 1.8 : joueur blesse (impulsion puis un paquet de velocite), dans la fenetre d'invulnerabilite (impulsion seule), evenement annule (rien).

### Patch 89 : exposition d'une explosion en combat moderne

- Cause : la marche du rayon (`pumpkin_world::clip`) part 1e-7 derriere son origine : un point pose sur la face du sol demarre dans le sol. Sur sol plat, la rangee des pieds etait perdue : exposition 36/45 au lieu de 1, donc degats et recul reduits d'un quart. Le 1.8 etait deja corrige (points releves de 1e-6, PR #46).
- Correctif : les points sont releves de 1e-6 en moderne comme en 1.8 ; en moderne le centre est releve d'autant, sinon une explosion posee au niveau du sol finit tous ses rayons sur la face (exposition 0, vu par `tnt_blocked_by_shield_still_pushes`). `clip.rs` n'est pas touche, le 1.8 ne change pas (son centre au niveau du sol garde ce defaut).
- Ecart restant : un rayon qui rase ou finit sur une face compte encore comme un impact dans `clip` (Java : non). L'amont le corrige dans `clip.rs` (Pumpkin-MC#4739), non repris : il changerait aussi les lignes de vue et le 1.8.
- Test : GameTest `explosion_exposure_matches_paper` (vraie TNT ; sol plat, derriere un bloc, derriere une dalle, en l'air, sur une dalle, derriere un mur) : en moderne, les degats mesures sur Paper 26.2-123 ; en 1.8, degats et vitesse releves avant le patch. Rouge sans le correctif (sol plat : 11.92 au lieu de 15.44).

### Patch 90 : l'objet tenu par un joueur est annonce aux autres

- Symptome : un joueur arme est vu les mains vides (`Gaspezia/Backlogs#424`) quand il entre a portee ou reapparait, et l'objet tenu reste perime apres un ramassage dans la case tenue, le dernier lancer, la derniere bouchee, `/give` ou `/clear`.
- Cause : la main principale d'un joueur est dans `PlayerInventory.main_inventory`, jamais dans `entity_equipment`. `TrackedEntity::add_pairing` ne lit que `entity_equipment` : casque envoye, epee non. Et rien ne compare l'equipement a chaque tick : seuls les chemins qui appellent `sync_hand_slot` ou `send_equipment_changes` l'annoncent. Vanilla : `ServerEntity.sendPairingData` envoie chaque emplacement, `LivingEntity.detectEquipmentUpdates` compare a chaque tick.
- Correctif : `add_pairing` ajoute l'objet tenu (`PlayerInventory::try_held_item`, lecture non bloquante) aux paquets Java et Bedrock. `LivingEntity.announced_equipment` garde, pour les joueurs, le dernier equipement diffuse (rempli par `send_equipment_changes`) ; `Player::detect_equipment_updates`, a chaque tick, diffuse les differences des deux mains et de l'armure (`ItemStack::are_equal` : objet, nombre, composants). Un changement deja diffuse n'est pas renvoye. Si l'inventaire est en cours d'ecriture pendant l'appairage, `equipment_resync` demande un envoi complet au tick suivant du joueur (sans attendre un verrou, donc sans interblocage possible). Ordre des verrous : inventaire puis `announced_equipment`, aucun verrou d'inventaire tenu pendant l'envoi.
- `ContainerImpl::eq` rendait toujours `false` : une boite de shulker remplie differait de sa propre copie et serait partie a chaque tick. Elle compare maintenant emplacements et piles, comme vanilla `ItemContainerContents.equals`.
- Comme vanilla : rien au joueur lui-meme, rien pour un spectateur (pas suivi par les autres) ; un joueur invisible garde son equipement annonce.
- Fichiers : `crates/pumpkin-core/src/world/entity_tracker.rs`, `entity/living.rs`, `entity/player.rs`, `crates/pumpkin-inventory/src/player/player_inventory.rs`, `crates/pumpkin-data/src/data_component_impl/block_entity.rs` ; test : `tools/pumpkin-headless-client-bot/src/bot_tests/held_item_broadcast.rs`.
- Tests : `BOT_TEST=held_item_broadcast`, deux vrais clients : objet pose dans la case tenue, objet inchange, changement deja synchronise (une seule annonce), dernier objet utilise, boite de shulker remplie (une seule annonce), seconde main, sortie puis retour a portee (epee et casque), appairage pendant une ecriture de l'inventaire, spectateur puis retour en survie, rien au porteur. Test unitaire `filled_container_equals_its_copy`. Rouge sans le correctif (commit de test seul), vert avec.
- Proposable upstream : oui (`upstream/master` @ `b8198bc7e` : meme `add_pairing`, aucune detection par tick, meme `ContainerImpl::eq` ; aucune PR ni issue trouvee).

### Patch 91 : info-bulle des degats 1.8

- Symptome (`Gaspezia/Backlogs#449`) : en `legacy_1_8` le serveur applique la table 1.8 (patch 28) mais le client affiche les valeurs modernes (hache en diamant au-dessus de l'epee).
- Correctif : `ItemStackSerializer` (meme mecanisme que le patch 35) envoie, pour les 20 armes et outils de la table, les `attribute_modifiers` de l'objet avec `minecraft:base_attack_damage` a la valeur 1.8 ; le client y ajoute la base 1 du joueur. La vitesse d'attaque et les autres modificateurs sont ceux de l'objet. Un objet qui a ses propres `attribute_modifiers` (ou leur suppression) n'est pas touche. L'objet du serveur ne change pas. Tranchant n'entre pas dans le chiffre affiche par le client 26.x (`ItemAttributeModifiers.Display.Default.apply` : montant + base du joueur).
- La table est dans `pumpkin-data` (`legacy_weapons::weapon_bonus`), lue par le serveur (`combat_legacy`) et par le serialiseur.
- Creatif : `SSetCreativeSlot::read` retire les composants ajoutes (identiques a ceux de l'envoi), epees comprises ; sans cela le serveur lirait l'objet comme redefini et les degats appliques changeraient.
- Clics d'inventaire : `AttributeModifiersImpl::get_hash` rendait 0, `AttackRangeImpl` et `ConsumableImpl` ne suivaient pas le codec du client : chaque clic sur ces objets resynchronisait la case. Les trois suivent `HashOps` (valeurs de reference calculees avec les classes du client 26.3, voir `component_hashes_match_the_client`). `get_f32_hash`, utilise par d'autres composants, garde l'octet de type 7 au lieu de 10 (hors perimetre).
- Limites : non verifie a l'ecran avec un vrai client ; un objet pris dans le menu creatif affiche la valeur moderne jusqu'au prochain renvoi de la case (comme la pose de blocage du patch 35).
- Fichiers : `crates/pumpkin-protocol/src/codec/item_stack_seralizer.rs`, `java/server/play/set_creative_slot.rs`, `crates/pumpkin-data/src/legacy_weapons.rs`, `data_component_impl/{mod,combat,food}.rs`, `crates/pumpkin-core/src/entity/combat_legacy.rs`.
- Tests : `pumpkin-protocol` `legacy_weapon_tests`.

### Patch 92 : les attributs sont envoyes au nouvel observateur

- Symptome (`Gaspezia/Backlogs#458`) : une entite vivante a l'attribut `scale` modifie garde sa taille normale pour un joueur qui arrive ensuite ; de meme pour les autres attributs synchronisables (vitesse, etc.), qui n'etaient diffuses qu'a leur changement.
- Cause : `TrackedEntity::add_pairing` n'envoyait pas `CUpdateAttributes`.
- Correctif : `add_pairing` envoie au seul nouvel observateur Java les attributs synchronisables de l'entite (`entity::attributes::syncable_properties` : valeur de base et modificateurs), apres les metadonnees et avant l'equipement et les passagers, comme vanilla `ServerEntity.sendPairingData`. Aucun paquet sans attribut. Le verrou des attributs est rendu avant la serialisation. Bedrock inchange.
- Ecarts : vanilla n'envoie que les instances creees dans son `AttributeMap` ; ici toutes celles du type d'entite existent, le paquet contient donc aussi des valeurs par defaut. Un changement fait sur un autre fil entre la lecture et la mise en file pourrait arriver avant l'ancienne valeur.
- Limites : non verifie a l'ecran avec un vrai client. Seuls les joueurs changent de dimension dans ce fork (`Entity::teleport` ne deplace pas une entite d'un monde a l'autre) ; un joueur qui change de monde est reapparie, donc couvert.
- Fichiers : `crates/pumpkin-core/src/entity/attributes.rs`, `world/entity_tracker.rs` ; test : `tools/pumpkin-headless-client-bot/src/bot_tests/attributes_on_pairing.rs`.
- Tests : `BOT_TEST=attributes_on_pairing`, deux vrais clients : mouton et joueur a l'echelle modifiee, ordre des paquets, entite non vivante, rien a l'observateur deja present.
- Proposable upstream : oui (`upstream/master` @ `2abfd3266` : `add_pairing`, dans `world/entities/entity_tracker.rs`, n'envoie pas les attributs).

### Patches 93 a 95 : deux correctifs de la 0.3.1 repris seuls, et leur protection

- 93 : en minant un bloc atteignable seulement en sautant, le client envoie `CancelledDigging` puis `FinishedDigging`, sans nouveau debut ; l'hote ignorait la fin et le bloc reapparaissait. La duree reste comptee depuis le debut du minage, comme vanilla. Test ajoute : `a_dig_resumed_after_an_abort_breaks_only_its_own_block`.
- 93, autre cas couvert : bouton maintenu sur un bloc repose au meme endroit, le client n'envoie pas de nouveau debut. Vanilla garde alors l'heure du premier minage ; voir le patch 95.
- 95 : sans lui, le patch 93 laissait un client modifie envoyer une fin seule sur un bloc repose (obsidienne d'un lit en BedWars) et le casser aussitot. `Player::break_block` remet `start_mining_time` au tick courant si le bloc casse est la cible. Un client normal compte lui aussi depuis zero. Meme test que le patch 93.
- 94 : `get_raw_packet` ne supporte pas l'annulation ; un keep-alive tombant au milieu d'un paquet jetait les octets deja lus. Tests amont dans `keep_alive.rs`.
- A la fusion de la 0.3.1 : prendre la version amont, garder le test du patch 93.

### Patch 96 : regles de jeu des plugins decalees en 26.4

- `from_wit_game_rule` convertissait par `transmute`, en supposant le meme ordre des deux cotes. En 26.4, `pumpkin-data` place `spawner_blocks_work` avant `spawn_mobs` et `command_blocks_work` avant `command_block_output`, pas `game-rules.wit`. La branche 26.3 n'est pas touchee : memes ordres.
- Un plugin qui relit sa regle ne voit rien : la lecture passe par la meme conversion.
- Les autres listes converties par position ont ete comparees le 2026-12-26 et concordent, sauf `EntityStatus` : `send_entity_status` convertit une position en discriminant non contigu (faux aussi en 26.3). Aucun de nos modes ne l'appelle ; non corrige.
- Test : `wit_game_rules_keep_their_name`.

### Patch 97 : entite cachee par defaut

- Sans lui, un plugin ne pouvait que cacher apres l'apparition : le paquet d'apparition partait, et un joueur reconnecte voyait tout.
- Le drapeau est pose avant l'ajout au suivi et ecrit dans le NBT de l'entite (`gaspezia:HiddenByDefault`) : il survit au dechargement du chunk et n'est jamais retire a la lecture.
- La liste des entites montrees est portee par le `Player`, ne retient que des entites cachees par defaut et deja suivies, et les oublie a leur retrait definitif et quand le joueur quitte un monde ou le serveur. Il faut alors lui remontrer. Une conversion ou une division de mob recopie le drapeau, et la nouvelle entite est a remontrer.
- Filtres, destinataire par destinataire : suivi (`broadcast_to_player`), liste des passagers (rien n est envoye a qui ne voit pas le passager qui change), teleportation, metadonnees et drapeaux Bedrock, attributs, effets, bras, coup critique ou enchante, degats (l attaquant cache est retire), fissures de bloc, laisse, ramassage, vitesse des projectiles, sons de `Entity::play_sound`, `play_entity_sound` et `make_sound`, et cote plugin `play-entity-sound`, `send-equipment-change`, `send-entity-status` et la camera.
- Non couvert : metadonnees qui nomment une autre entite (cible d un laser, entite accrochee par un hamecon, fusee attachee), sons de position joues ailleurs (`world.play_sound` dans le code d un mob), particules (dont la vibration qui vise une entite), equipes et scores (ils nomment une entite par son UUID ou son pseudo), proprietaire d un projectile dans son paquet d apparition, barre de boss, paquets qu un plugin construit et envoie lui-meme (`send-packet`), camera posee par `/spectate` ou ecran de monture, pont Bedrock (aucun essai). A cacher des entites silencieuses et inertes (displays, porteuses).
- Compatibilite : ajout seul dans le WIT, les plugins deja compiles se chargent.
- Fichiers : `entity/mod.rs`, `entity/player.rs`, `entity/living.rs`, `world/mod.rs`, `world/entity_tracker.rs`, `pumpkin-wasm-host` (`player.rs`, `world.rs`), WIT v0.2.
- Tests : `cargo test -p pumpkin-core --lib hidden_by_default` (paquets lus chez de vrais clients Java en memoire, tout paquet non classe fait echouer) et `cargo test -p pumpkin-wasm-host hidden_spawn`.
- Proposable upstream : oui.

### Patch 98 : monde par defaut choisi par un plugin, reglages d'un monde sans level.dat

- `server.set-default-world(name)` (WIT v0.2, ajout seul) : l'overworld nomme passe en tete de `server.worlds`. Arrivee (nouveau joueur ou dimension enregistree), reapparition et expediteurs sans monde le visent, et l'ancien monde par defaut peut etre decharge. Pourquoi : un serveur a plusieurs cartes demarrait sur `void` et ne pouvait ni y faire arriver les joueurs ailleurs, ni le decharger (Backlogs#385).
- Connexion en cours : le monde choisi est compte des le choix (`World::joining`) ; `unload-world` le refuse tant que la connexion n'est pas finie, et un joueur en cours de connexion n'est pas change de monde (`teleport` sans effet, a reessayer).
- Mort dans l'ancien monde par defaut, sans point de reapparition : reapparition dans le nouveau. Ailleurs, rien ne change (un mort d'un monde d'arene y reste).
- Demarrage : sans `level.dat`, les reglages de `data/minecraft/world_gen_settings.dat` sont desormais repris (comme le fait deja `create-world`) au lieu d'etre ecrases par une generation vanilla. C'est ce qui remplissait `void` de terrain.
- `server.create-void-world(name) -> result<world>` (ajout seul) : comme `create-world`, mais un dossier sans reglages de generation recoit ceux d'un monde plat d'air (`worlds::load` de gapi-rs). Des reglages presents sont conserves tels quels.
- Fichiers : `pumpkin-core` (`server/mod.rs`, `world/mod.rs`, `entity/player.rs`, `lib.rs`), `pumpkin-wasm-host` (`server.rs`, `bindings.rs`), WIT v0.2 `server.wit`.
- Tests : `cargo test -p pumpkin-core --lib default_world_tests`.
- Arrivee et dechargement ne se croisent plus : un transfert revalide le monde d'arrivee apres ses evenements et le garde jusqu'a l'inscription du joueur ; `unload-world` refuse un monde deja en cours de dechargement ; une connexion refusee libere son monde aussitot. `create-void-world` reprend le seed du `level.dat` du dossier s'il en a un.
- `server.hold-logins(timeout-millis, message)` (ajout seul) : toute connexion attend, avant que son login reussisse (un proxy garde le joueur ou il est, y compris en cas de refus), qu'un `set-default-world` reussisse (y compris sur le monde deja par defaut). Delai depasse : refus avec le message du plugin ; client parti ou arret du serveur : la tache finit. Sans appel, rien ne change. Pourquoi : un proxy connecte les joueurs des l'allocation, avant que le plugin ait charge sa carte, et un plugin ne peut pas attendre au pre-login (un seul appel invite a la fois). Appele dans `on-load`, avant que le serveur accepte des connexions. Une coupure n'est pas vue tant que des octets restent a lire (borne par le delai ; un client n'envoie rien en attendant son login). Fichiers en plus : `net/java/pending.rs`, `net/java/login/encryption_response.rs`, `net/bedrock/mod.rs`, `pumpkin-protocol` (`java/packet_decoder.rs`, `closed`).
- `server.world-exists(name) -> bool` (ajout seul) : monde charge ou dossier present. `has-world` ne voit que les mondes charges, et charger un nom inconnu cree un monde vide.
- A redeclarer en `#[api]` au passage sur la 0.3.1 d'upstream (#5138). Proposable upstream : la reprise des reglages, oui ; le monde par defaut, a discuter.

### Patch 99 : l'equipement d'un joueur cache ne part plus a l'arrivee

- `spawn_java_player` envoyait a l'arrivant l'objet en main et l'armure de tous les joueurs, meme caches par un plugin ou hors de portee (Backlogs#500). Ce bloc est retire : l'equipement vient de l'appariement du suivi des entites, donc seulement a qui voit le joueur, y compris quand il redevient visible. L'autre sens passait deja par le suivi.
- Test : `cargo test -p pumpkin-core --lib a_join_keeps_the_gear`.
- Amont (`upstream/master` @ `7e06dabc2`) : pas corrige. Proposable upstream : oui.

## Mise a jour du 2026-12-07 : API plugin v0.2 d'upstream (branche `gaspezia-next`)

Gaspezia/Backlogs#293. Fusion de `upstream/master` @ `3a28fa8db` (158 commits depuis `2285efe83`, dont #4606 « add v0.2 guest SDK » et #4609 « event devient une ressource ») dans `gaspezia` @ `98836825c`, par `git merge` comme `update.sh` (pas de rebase, pas de relecture des PR). `gaspezia` ne bouge pas tant que les 7 modes ne sont pas valides en staging.

- Conflits : 46 fichiers. Les 13 fichiers du SDK invite `crates/pumpkin-plugin-api-v0_2` sont repris d'upstream ; 33 fichiers resolus a la main, par domaine (WIT et SDK, hote plugin, explosions, mobs, joueur et entites, monde, outillage), puis des commits de portage.
- Dependances : wasmtime 50.0.1 -> **51.0.0**, wit-bindgen 0.63 -> **0.64** (SDK invite et plugins), WASI p3 inchange (`0.3.0`). Un plugin (gapi-rs, modes) doit passer a wit-bindgen 0.64 en meme temps que le SDK : deux versions dans un meme plugin compilent, mais le `spawn_local` de 0.63 sous un export 0.64 peut paniquer.
- Evenements (#4609) : un `event` est une ressource WIT (`get-<x>` / `set-<x>`), l'hote implemente `ToFromWasmEvent { to_wasm_event, from_wasm_event(data: Self::Wit), apply_wasm_event }`, et le coeur tire par valeur : `ev = fire_blocking(&server, ev)`, `ev = fire(&server, ev).await`.
- Configuration : upstream lit `pumpkin.toml` par `toml-spanner` (#4395), plus par serde. `CombatMode` derive `toml_spanner::Toml` (variantes `modern` / `legacy_1_8`) et `PVPConfig.combat` a `#[toml(default)]`. Sans cela, `[pvp] combat = "legacy_1_8"` etait refuse et Arena / BedWars repassaient en combat moderne. Test : `pumpkin-config` `pvp_combat_is_read_through_toml_spanner` (lecture par `parse_configuration`, le chemin du serveur ; valeur inconnue : moderne et diagnostic).
- Outillage : les tests bots des patchs 54 et 65 passent dans `tools/pumpkin-headless-client-bot/src/bot_tests/` (upstream a remplace `tools/pumpkin-tester`, #4480). `update.sh` ne refusionne plus la PR #3962. Le `Jenkinsfile` construit aussi `gaspezia-next`, qui ne pousse que `pumpkin:<sha>` (jamais `:gaspezia`).

### Patchs abandonnes (couverts upstream), avec la preuve

Chaque preuve est un `git grep` sur `upstream/master` @ `3a28fa8db`.

| # | Preuve upstream | Tests du fork |
|---|---|---|
| 1 | `crates/pumpkin-plugin-api-v0_2/Cargo.toml:2` `name = "pumpkin-plugin-api-v0_2"` (#4606 `032332feb`, #4609 `2b573c1a0`) : meme crate, meme chemin. Le fork n'y garde que 2 lignes : reexport `FireworkExplosion, FireworkShape` (patch 5) et `EntityExplodeEvent` dans la section `by_ref` de `events/kinds.rs` (patch 23 : le record contient une `list`, wit-bindgen genere `set` par reference). | - |
| 2 | #3466 (`2e5b41fc5`) : `confirm_teleport.rs:25` `Some(_) => return` (id perime ou inconnu ignore), `:26` `None if confirm_id.0 != player.teleport_id_count... => return`, kick seulement pour le dernier id deja confirme : la semantique du patch. | `classify_confirm` et son test retires avec la fonction ; upstream a `a_teleport_moves_the_view_once_confirmed_without_a_client_move`. |
| 8 | #4160 (`6cabc0189`) : `wasm-host-v0_2/src/world.rs:3113` `from_wit_sound`, `:3117` `let index = sound as usize`, puis `Sound::slice().get(index)` (meme liste, meme ordre). | `wit_sound_maps_one_per_category` garde (adapte au `Result`) ; `sound_names_stay_unique_once_normalized` retire (table par nom supprimee). |
| 9 | #4687 (`968a7f6be`) : `data_component.rs:337-343`, `CustomNameImpl::serialize` encode le composant (`encode_for_version(V_26_3)`). | `custom_name_keeps_its_styles_on_the_wire` garde : il passe sur le code upstream. |
| 22 | `entity/falling.rs:235-236` : `world.cancelled_by_plugin(|| EntityChangeBlockEvent::new(..))` a l'atterrissage, bloc lache en objet si annule. | aucun |
| 53 | `world/explosion.rs:112` « Vanilla scales by the doubled radius, not the power » : `* 7.0 * radius`, `radius = power * 2`. | `damage_amount_matches_vanilla_for_tnt_fireball_and_sheep` retire (il visait `vanilla_damage_amount`, supprimee). |

Partiels ou gardes en double :
- 51 (disparition des mobs) : upstream a les surcharges `remove_when_far_away` de `villager/mod.rs:1462`, `wandering_trader.rs:635`, `iron_golem.rs:203`, `snow_golem.rs:195`, `copper_golem.rs:396`, `axolotl.rs:433`, `ocelot.rs:184`, `nautilus/mod.rs:643`, et `nautilus_requires_custom_persistence` (`nautilus/mod.rs:409`). Le fork garde `despawn_decision` (et ses tests ; `check_despawn` n'a pas change upstream depuis `2285efe83`), `requires_custom_persistence` par defaut avec le raid actif, shulker et warden (absents upstream), et la WIT `mob.set/get-remove-when-far-away`. `passive/nautilus.rs` du fork est supprime (upstream : `passive/nautilus/mod.rs`). La suppression en Peaceful (`Mob.java:691`) est laissee a la boucle du monde d'upstream (#4639), qui la fait a la place du mob dans la liste, avant son tour : `check_despawn` du fork, appele pendant le tick du mob (donc pendant celui de sa monture pour un passager), ne la fait plus (test upstream `mounted_wither_ticks_in_peaceful_only_if_its_vehicle_goes_first`).
- 54 (recentrage a la teleportation) : #4737 (`0a9ab1304`) recentre a la confirmation (`confirm_teleport.rs:21`, `chunker::update_position`). Le fork recentre aussi a l'envoi (`request_teleport`). Les deux restent (appel idempotent) jusqu'a ce que le test bot `teleport_recenter` tranche. Le test upstream `a_teleport_moves_the_view_once_confirmed_without_a_client_move` verifiait que la vue ne bouge PAS avant la confirmation : son assertion intermediaire attend maintenant la nouvelle zone (commentee « patch 54 »). Si le patch 54 est abandonne, rendre l'assertion d'upstream.

### Patchs reecrits sur le nouveau systeme d'evenements

| # | Travail |
|---|---|
| 6 | `events/dialog.rs` fusionne sans conflit ; recompile. |
| 20 | `final-damage` et `health` : champs WIT fusionnes ; `from_wasm_event(data: Self::Wit)` de `EntityDamageEvent` et `EntityDamageByEntityEvent`. |
| 23 | `blocks` et `owner-id` : `from_wasm_event` ; SDK `by_ref` (ci-dessus) ; explosion : la liste vient du `get_blocks_to_destroy` d'upstream (cache #4714, `Vec<BlockPos>` melange), `Explosion::blocks_to_destroy` la lit avant l'evenement et `explode(world, Option<Vec<BlockPos>>)` la recoit taillee par les plugins. |
| 39 | `World::explosion_event` et `run_explosion` au `fire_blocking` par valeur. |

### Autres reports a noter

- 3, 26, 47 : appels `fire` / `fire_blocking` par valeur (le patch 47 garde l'envoi non attendu des evenements de descente, par clones).
- 13 : le feu est pose apres le depot des objets, comme vanilla (`interactWithBlocks` puis `createFire`).
- 15, 41, 44 : repris dans le `damage_entities` d'upstream (cache de blocs, `next_pass` par entite). Upstream inflige maintenant les degats meme sans exposition (formule vanilla, 1 au moins), comme le 1.8 du fork : l'exception 1.8 disparait. `calculate_exposure` lit le cache (`BlockAccessor`) et garde le parametre `legacy` (rangee des pieds).
- 17 : la seconde suppression reste retiree, sur les nouveaux appels generes (`call_handle_task`, `call_on_unload`, `call_handle_generate_phase`).
- 33 : le blocage a l'epee 1.8 s'applique avant `actually_hurt`, ou upstream a deplace armure, enchantements et absorption.
- 34 : `Player::get_gravity` delegue a `LivingEntity::get_gravity` d'upstream (meme attribut `GRAVITY`).
- 36 : le pas d'un projectile lance respecte `has_no_gravity` (upstream) dans les deux ordres, moderne et 1.8.
- 21 : `leash_to` et `unleash` du coeur renvoient maintenant un booleen (#4647, laisses refaites) ; l'hote l'ignore (les fonctions WIT n'ont pas de resultat) : un evenement de laisse annule laisse la laisse en l'etat.
- 28 : `fall_distance` est passe sur `Entity` en `f64` ; `is_critical` le prend en `f64`. `on_post_attack` recoit la victime (`EntityBase`) et le type de degats.
- 51 : `axolotl.rs` et `ocelot.rs` gardent les surcharges d'upstream (la fusion avait garde les deux copies).

## Mise a jour du 2026-12-22 : Minecraft 26.4.1 (branche `rebase/329-amont`)

Gaspezia/Backlogs#329. Trois fusions (`git merge`, pas de rebase) de l'amont : `08e8db0cd`, `417e282b3`, `95f537e27`. Les patchs 86 a 90, arrives entre-temps sur `gaspezia`, sont integres avant la troisieme.

- Minecraft 26.4.1, protocole 779. WIT `pumpkin:plugin@0.2.1`.
- WASI p2 n'est plus charge : le fork, gapi-rs et les 7 modes basculent ensemble. Les plugins visent `wasm32-wasip3` (Rust 1.100 au minimum).
- Crates renommees : `pumpkin-plugin-api-v0_2` devient `pumpkin-plugin-api` ; `pumpkin-wasm-host-v0_1`, `-v0_2` et `-common` sont fondus dans `pumpkin-wasm-host`. La feature `plugin-v0_2` n'existe plus. Les chemins cites plus haut dans ce fichier datent d'avant.

### Patchs abandonnes (couverts upstream)

| # | PR upstream | Preuve |
|---|---|---|
| 10 | #4889 `97fa128e2` | `set_forced` / `set_with_force`, meme code |
| 54 | #4737 `0a9ab1304` | la vue est recentree a la confirmation (`confirm_teleport.rs`) ; le bot `teleport_recenter` confirme maintenant comme un vrai client et passe sans le patch |
| 56 | #3238, #4925 | `refresh_heightmaps` (`worker_logic.rs`), `recompute_heightmaps_from_blocks` (`proto_chunk.rs`), `uniform_level` (`chunk/format/mod.rs`), `Empty(level)` envoye par `section()` (`light.rs`) |
| 57 | #3238 | `process_loaded_chunk` repart de `LightContainer::new_empty(0)` |
| 58 | #3238 | `lighting/engine/mod.rs` : `LightPropagator::propagate` parcourt tout le cache |
| 66 | #4921 `55df667f5` | `Weak<dyn InventoryPlayer>` dans `SyncHandler` |
| 67 | #4906 `0e1fa04a3` | notre contribution |
| 69 | #4923 `40348eb1f` | notre contribution, duree en ticks partout |
| 70 | #4926 `31861404f` | notre contribution |
| 74 | #4955 `38ce91d3d` | notre contribution, `Player::change_selected_slot` |
| 82 | #5095 `b8198bc7e` | notre contribution ; commit posterieur a la cible `95f537e27`, `use_item_on.rs` en est repris par avance |
| 83 | #4924 `9dccd4ad4` | `retired` et `TrackingViewer` |

Patch 54, limite connue : l'amont ignore une confirmation dont l'id n'est plus le dernier. Un joueur teleporte loin plus vite que son aller-retour reseau ne voit sa vue suivre qu'a la fin de la serie. Aucun mode ne le fait. Si le besoin arrive : `chunker::update_position` a la fin de `Player::send_teleport`.

Mondes crees par un plugin (amont #5003) : chaque monde lit son `level.dat` et son `game_rules.dat` au lieu de partager ceux du monde par defaut. `/gamerule` n'agit que sur le monde par defaut ; les regles qu'un mode ne pose pas viennent de la carte ; une vraie reapparition lit le point de spawn du monde par defaut. A verifier en staging.

Patch 82 : l'amont ne renvoie que le bloc clique quand la protection du spawn refuse le clic. Le fork renvoie aussi le voisin (`use_item_on.rs`, test bot `pose_ack`). Proposable upstream ; sans effet chez nous (`spawn_protection = 0`).

Le test `uniform_light_is_sent_as_a_full_section` (patch 56) est retire : l'amont a `uniform_lit_section_below_terrain_gets_an_array`.

### Patchs reecrits pendant la troisieme fusion

| # | Travail |
|---|---|
| 7, 64 | Envois separes Java et Bedrock en amont : `ScoreboardTarget::send_objective` et `send_team` ne portent plus que le paquet Java. Le registre `Announced` par joueur reste. |
| 11 | `format!("{error:?}")` est passe dans `pumpkin-plugin-runtime/src/executor/driver.rs` (`executor.rs` supprime en amont). |
| 30 | La relecture de la liste des caches sous le verrou est dans `TrackedEntity::insert_viewer`. |
| 18 | `hide-player` et `show-player` cherchent le joueur sur tout le serveur pour l'entree de tab, que l'amont partage entre les mondes (#5075). |
| 41 | La branche 1.8 suit aussi `accepts_push_impulses` et ignore les charges de vent. |
| 48 | Commande `/combat` retiree (aucun usage) ; `[pvp] combat`, `Server::set_combat_mode` et la fonction WIT restent. |
| 79 | Changement de monde repris de la PR Pumpkin-MC#5035 : aucune attente entre la sortie d'un monde et l'entree dans l'autre. La garde de transit (patch 78) reste. A la connexion, la cle du spawn est celle du monde qui le porte (#4935). |
| 80 | La regle amont de zone (`should_prevent_fall_damage_in_area`) reste retiree, avec l'assertion amont qui l'appelait. |
| 85 | Un coup entierement bloque ouvre toujours la fenetre de 20 ticks. |
| 88 | Le paquet d'explosion 26.4 ne porte plus de recul : le client 26.4 le recoit par `CAddEntityMotion`, les plus anciens par `playerKnockback`. Meme choix pour le conducteur Java d'un vehicule. |
| 90 | La main principale du joueur est ajoutee dans `send_pairing` (Java) et `send_bedrock_equipment` (Bedrock). |

## Mise a jour du 2026-12-27 : Pumpkin 0.3.1 (branche `chore/pumpkin-0.3.1`)

Fusion du tag `0.3.1+26.4.1-26.70` (`07c5eb107`) en quatre etapes. La derniere, upstream #5138,
genere le WIT, les liaisons de l'hote et le SDK a partir des declarations `#[api]` de
`crates/pumpkin-plugin-host/src/*.rs`. Une fonction ou un champ a nous s'ajoute donc LA
(`#[api(since = "0.2.1")]`), puis :

```bash
cargo run -p pumpkin-codegen -- event-wit-sync   # regenere
cargo run -p pumpkin-codegen -- api check        # verifie, comme la CI
```

Ne plus jamais editer a la main `crates/pumpkin-plugin-wit/v0.2/*.wit` ni les fichiers `generated`.

- **Fonctions redeclarees** : `player` (`spawn-particles-data`, `hide-entity`, `show-entity`,
  `launch-fireball`), `server` (`get-process-info`, `get/set-combat-mode`, `world-exists`,
  `create-void-world`, `set-default-world`, `hold-logins`), `entity` (laisse, `get/set-owner`),
  `mob` (`set-leash-holder`, `set/get-remove-when-far-away`), `world` (particules avec donnees,
  `spawn-primed-tnt`, `spawn-firework`, `spawn-hidden-entity-with-uuid`), interface `mannequin`.
- **Types deplaces** : `particle-data` et ses enregistrements vivent dans l'interface `world`
  (`particles.wit` est genere depuis les donnees du jeu). Le module `particles` du SDK les
  reexporte : le code des modes ne change pas. `combat-mode.legacy-1-8` s'ecrit `legacy18`,
  meme nom Rust (`Legacy18`).
- **Champs d'evenements** (`final-damage`, `health`, `owner-id`, `replacement`) : dans
  l'enregistrement de base. Les « extensions » d'upstream refusent les evenements `selective` et
  les ressources. Le generateur accepte en plus un `Option<ItemStack>` modifiable
  (`events/conversion.rs`). `replacement` a `None` veut dire « il ne reste rien ».
- **Correctifs de comportement gardes**, upstream ayant toujours le defaut : 12 (vitesse
  diffusee), 13 (feu du cratere), 17 (tampon de `handle-generate-phase` libere deux fois ; les
  autres cas sont couverts), 96 (regles de jeu par nom), armures annoncees en un seul paquet,
  dialogues `peek`/`pop` envoyes comme `close`, gardes `can_see_entity` des paquets d'entite.
- **Canne a peche (37)** : code d'upstream (#5318) repris, branche 1.8 remise par-dessus
  (`tick_legacy`, touche a 0 degat).
- **Doublons retires** : nos `get_map_hash` et `get_list_hash` de `pumpkin-data`.
- `world/mod.rs` a ete decoupe upstream : nos ajouts ont suivi dans `info.rs`, `broadcast/`,
  `effects/` et `explosion/`.

## CI du fork

- Jenkins (job `Pumpkin`, multibranch) : construit `gaspezia` (image `pumpkin:<sha>` + `pumpkin:gaspezia`) et, depuis le 2026-12-07, `gaspezia-next` (image `pumpkin:<sha>` seule). Filtre de branches du job : `gaspezia|gaspezia-next`.
- `rust.yml`, job `Run lints` : le runner hebergé tuait le job (exit 143, aucun pas en échec, vers 1 min 30) pendant clippy sur `pumpkin-core` (mémoire). Le job ajoute 8 Go de swap et limite `CARGO_BUILD_JOBS=2`. Diagnostic : SIGTERM sans message d'erreur, toujours au même endroit, reproductible sur run neuf.

## Journal des mises a jour

| Date | Commits upstream integres | Conflits | Duree | Build |
|------|---------------------------|----------|-------|-------|
| 2026-11-10 | base initiale (`eda69440e`) | - | - | OK en local (~28 min) |
| 2026-11-10 | essai à blanc de `update.sh` (clone jetable, non poussé) : 16 commits upstream jusqu'à `d393d3581` | aucun | 26 min 16 s | OK ; `Cargo.lock` modifié par le build (restaurer avant le prochain `update.sh`, qui exige un arbre propre) |
| 2026-11-16 | `upstream/master` @ `2285efe83` (89 commits depuis `eda69440e`) + tete de la PR #3962 `cc9102bd2` ; avance du 25/11 (decision de Bastien) | 4 : `v0.2/world.wit` + `wasm-host-v0_2/src/world.rs` (upstream a ajoute le meme `get-loaded-chunk-count` : version upstream gardee) ; `pumpkin-core/src/world/mod.rs` (patch 3 reinsere apres la reorganisation de `spawn_java_player`, #3708) ; `Cargo.lock` (`pumpkin-plugin-helpers` retire par la PR #3962) | verification 14 min 17 s (debug, sans LTO) | clippy + tests `pumpkin-wasm-host-v0_2` (19) OK ; `cargo check -p pumpkin --features plugin-v0_2` OK ; gapi-rs : clippy wasm OK contre le nouveau SDK |
| 2026-11-19 | aucun (patch 8 seul, sans fusion upstream) | aucun | - | tests `pumpkin-wasm-host-v0_2` (son) OK |
| 2026-11-19 | aucun (patch 9 seul, sans fusion upstream) | aucun | - | tests `pumpkin-protocol` OK |
| 2026-11-19 | aucun (patch 10 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-19 | aucun (patch 4 : ajout de `memory-working-set`, sans fusion upstream) | aucun | - | tests `pumpkin-wasm-host-v0_2` OK |
| 2026-11-19 | aucun (patch 11 seul, sans fusion upstream) | aucun | - | `cargo check` des crates touchees OK |
| 2026-11-20 | aucun (patch 17 seul, sans fusion upstream) | aucun | - | `cargo clippy -p pumpkin-wasm-host` OK |
| 2026-11-20 | aucun (patch 12 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 13 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 14 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 15 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 16 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 18 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 19 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 20 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 21 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 22 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 23 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 24 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 25 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 26 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK |
| 2026-11-20 | aucun (patch 27 seul, sans fusion upstream) | aucun | - | tests `pumpkin-config` OK |
| 2026-11-20 | aucun (patch 28 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` `combat_legacy` OK |
| 2026-11-20 | aucun (patch 29 seul, sans fusion upstream) | aucun | - | clippy + tests `pumpkin-core` `combat_legacy` OK |
| 2026-11-20 | aucun (patch 30 seul, sans fusion upstream) | aucun | - | tests `pumpkin-core` `entity_tracker` OK |
| 2026-11-20 | aucun (patch 31 seul, sans fusion upstream) | aucun | - | tests `pumpkin-wasm-host-v0_2` OK |
| 2026-11-20 | aucun (patch 32 seul, sans fusion upstream) | aucun | - | tests `pumpkin-wasm-host-v0_2` OK |
| 2026-11-20 | aucun (patch 33 seul, sans fusion upstream) | aucun | - | clippy + tests `pumpkin-core` `combat_legacy` OK |
| 2026-11-21 | aucun (patchs 39 a 44 seuls, sans fusion upstream) | aucun | - | tests `pumpkin-core` OK, CI Linux verte, banc Paper 1.8.8 |
| 2026-12-07 | `upstream/master` @ `3a28fa8db` (158 commits depuis `2285efe83`, dont #4606 et #4609), sur `gaspezia-next` ; la PR #3962 n'est plus refusionnee | 46 fichiers : SDK invite repris d'upstream (13), 33 resolus a la main par lots (voir « Mise a jour du 2026-12-07 ») | `cargo check` vert en 7 passes (00:29 a 00:52, attente du verrou comprise), release 43 min 30 s (LTO fat, `CARGO_BUILD_JOBS=2`) | `cargo check -p pumpkin --features plugin-v0_2` OK ; clippy `-D warnings` (core, wasm-host, wasm-host-v0_2, world, protocol, config) OK ; tests : config 36, protocol 203, wasm-host-v0_2 32, world 6 cibles (lumiere, sauvegarde), core 121 cibles (combat_legacy, explosion, scoreboard, entity_tracker, border, synched_entity_data, swing, teleport, hunger, disparition des mobs) OK ; `cargo build --release -p pumpkin --features plugin-v0_2` OK ; gabarit runtime de gapi-rs lu par `--init-settings` sans diagnostic, `combat = "legacy_1_8"` garde (6 cles nouvelles ajoutees par le serveur : `allow_flight`, `initial_enabled_packs`, `initial_disabled_packs`, `networking.proxy.haproxy`, `networking.java.book_size`, `advancement.enabled`) |
| 2026-12-12 | aucun (patch 68 seul, sans fusion upstream) | aucun | - | harnais de bots `plugin_passengers` rouge puis vert, clippy `pumpkin-core` et hotes OK |
| 2026-12-13 | aucun (patch 77 seul, sans fusion upstream) | aucun | - | harnais de bots `hunger_events` rouge puis vert, clippy `pumpkin-core` et bots, tests `hunger` |
| 2026-12-14 | aucun (patch 78 seul, sans fusion upstream) | aucun | - | harnais de bots `player_lookup_transit` rouge puis vert, clippy `pumpkin-core` et bots, tests `server` |
| 2026-12-16 | aucun (patch 79 seul, sans fusion upstream) | aucun | - | harnais de bots `world_key` rouge puis vert, banc client 26.2 reel, clippy `pumpkin-core`, `pumpkin-protocol` et bots |
| 2026-12-16 | aucun (patch 80 seul, sans fusion upstream) | aucun | - | GameTests `fall_damage_beside_cushioning_blocks` et `fall_damage_cushioning_blocks` rouges puis verts en CI |
| 2026-12-22 | aucun (patch 90 seul, sans fusion upstream) | aucun | - | harnais de bots `held_item_broadcast` rouge puis vert, clippy `pumpkin-core`, `pumpkin-inventory` et bots |
| 2026-12-22 | `upstream/master` @ `95f537e27`, en trois fusions, sur `rebase/329-amont` | 12, puis 17, puis 36 fichiers (voir « Mise a jour du 2026-12-22 ») | - | `cargo check`, clippy `-D warnings` et fmt verts ; 2 745 tests unitaires, 331 GameTests et 42 controles bots sans echec. Pas encore d'essai en jeu ni d'image. |
| 2026-12-27 | tag `0.3.1+26.4.1-26.70` (`07c5eb107`), en quatre fusions, sur `chore/pumpkin-0.3.1` | voir « Mise a jour du 2026-12-27 » | - | Rust 1.101 : `api check`, clippy `-D warnings` (tout le depot sauf `pumpkin-data`), tests unitaires, 353 GameTests et tous les controles bots. `write_world_info_reports_final_rename_failure` echoue seulement en root. `interrupted_join_transfer_releases_both_worlds_during_a_save` a depasse 30 s une fois sous forte charge, puis 340 reussites de suite. Pas encore d'essai en jeu. |
