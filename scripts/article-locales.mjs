/**
 * Siegu landing — translated article content (compare pages, import guides, blog).
 *
 * One source of truth for every article in all 8 locales. The English
 * entries reproduce the original hardcoded copy exactly; the other locales
 * are best-effort translations in plain language. No en dashes or em dashes
 * in translated copy. Nothing here invents claims, stats, or testimonials.
 * Native review of the non-English copy is still an open item.
 *
 * Body HTML is authored per locale (same structure, translated text).
 * Links to other site pages are written as bare filenames, exactly like the
 * English originals: article-to-article links resolve in the same directory
 * for every locale, and generate-pages.mjs prefixes root links (pricing,
 * download, docs, ...) with ../ for locale variants.
 *
 * Hero text for compare-immich and guide-apple-photos comes from the locale
 * JSON files (compare_immich.* / guide_apple_photos.*), not from here, so
 * the JS i18n pass and the generated HTML can never disagree. Their content
 * objects therefore carry no hero fields; the generator fills them in.
 */

export const LOCALES = ['en', 'nl', 'fr', 'es', 'pap', 'de', 'it', 'pt'];

export const OG_LOCALE = {
  en: 'en_US', nl: 'nl_NL', fr: 'fr_FR', es: 'es_ES',
  pap: 'pap_AW', de: 'de_DE', it: 'it_IT', pt: 'pt_PT',
};

export const ARTICLE_FILES = [
  'blog.html',
  'compare.html',
  'compare-immich.html',
  'guide-google-photos.html',
  'guide-apple-photos.html',
  'family.html',
  'photographers.html',
  'compare-apple-photos.html',
  'google-photos-alternative.html',
];

/* ---------- Body templates (shared by every locale) ---------- */

export function compareMain(c, hero) {
  const i18n = hero.i18n || null;
  const rows = c.tableRows
    .map((r) => `                <tr><td>${r[0]}</td><td>${r[1]}</td><td>${r[2]}</td></tr>`)
    .join('\n');
  const bullets = c.bullets
    .map((b) => `            <li><strong>${b.strong}</strong> ${b.text}</li>`)
    .join('\n');
  const intro = c.introParas.map((p) => `          <p>${p}</p>`).join('\n\n');
  return `
    <section class="page-hero">
      <div class="container">
        <p class="eyebrow"${i18n ? ` data-i18n="${i18n.eyebrow}"` : ''}>${hero.eyebrow}</p>
        <h1${i18n ? ` data-i18n="${i18n.title}"` : ''}>${hero.title}</h1>
        <p class="sub"${i18n ? ` data-i18n="${i18n.sub}"` : ''}>${hero.sub}</p>
      </div>
    </section>

    <section class="section page-body">
      <div class="container">
        <div class="narrow">
          <h2>${c.introTitle}</h2>
${intro}

          <h2>${c.glanceTitle}</h2>
          <div class="compare-wrap">
            <table class="compare-table">
              <thead>
                <tr><th></th><th>${c.tableHead[0]}</th><th>${c.tableHead[1]}</th></tr>
              </thead>
              <tbody>
${rows}
              </tbody>
            </table>
          </div>

          <h2>${c.bulletsTitle}</h2>
          <ul>
${bullets}
          </ul>

          <p>${c.closing}</p>
        </div>
      </div>
    </section>`;
}

export function guideMain(c, hero) {
  const i18n = hero.i18n || null;
  const steps = c.steps
    .map((s) => `            <li>
              <h3>${s.h}</h3>
${s.paras.map((p) => `              <p>${p}</p>`).join('\n')}
            </li>`)
    .join('\n');
  return `
    <section class="page-hero">
      <div class="container">
        <p class="eyebrow"${i18n ? ` data-i18n="${i18n.eyebrow}"` : ''}>${hero.eyebrow}</p>
        <h1${i18n ? ` data-i18n="${i18n.title}"` : ''}>${hero.title}</h1>
        <p class="sub"${i18n ? ` data-i18n="${i18n.sub}"` : ''}>${hero.sub}</p>
      </div>
    </section>

    <section class="section page-body">
      <div class="container">
        <div class="narrow">
          <ol class="guide-steps">
${steps}
          </ol>
          <div class="guide-note">
            <p><strong>${c.note.strong}</strong> ${c.note.text}</p>
          </div>
          <p class="sub" style="margin-top:24px">${c.closing}</p>
        </div>
      </div>
    </section>`;
}

export function blogMain(c) {
  return `
    <section class="page-hero">
      <div class="container">
        <p class="eyebrow">${c.hero.eyebrow}</p>
        <h1>${c.hero.title}</h1>
        <p class="sub">${c.hero.sub}</p>
      </div>
    </section>

    <section class="section page-body">
      <div class="container">
        <div class="narrow">
          ${c.posts.map((b) => `
          <article class="blog-post" id="${b.id}">
            <p class="blog-date">${b.label}</p>
            <h2>${b.title}</h2>
            ${b.body}
          </article>`).join('\n')}
        </div>
      </div>
    </section>`;
}

/* ---------- Article content ---------- */

export const ARTICLES = {
  'blog.html': {
    en: {
      title: 'Siegu blog — notes from building a private photo library',
      description: 'Thoughts on building a private, local-first photo library: why private by design beats a privacy policy, how on-device AI works, and more from the Siegu project.',
      hero: {
        eyebrow: 'Blog',
        title: 'Notes from the Siegu project',
        sub: 'What it\'s like building a private, local-first photo library &mdash; from the person building it.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "December 2026",
          title: "How to download all your Google Photos",
          body: `

            <p>The only official way to get your whole Google Photos library out in one go is Google Takeout. Go to takeout.google.com, sign in to the account that holds the photos, deselect everything except Google Photos, and create the export. Google emails you a download link when it is ready.</p>
            <p>Pick the options that fit a one-off move: send the download link by email, one-time archive, zip files, and the 50 GB archive size so a big library splits into fewer parts. A large library can take from a few minutes to a few days to prepare, and the link lasts about 7 days, so download every part before it expires.</p>
            <p>Downloading does not delete anything from Google's servers, so your library stays put until you decide what to do with it. One heads-up: Takeout puts the date Google stored in a separate JSON file next to some photos, so check the dates after you import. <a href="guide-google-photos.html">Our Google Photos import guide</a> walks through the whole move, dates included.</p>
            <p>Once the files are on your disk, Siegu can index them locally and you can search them without uploading anything again. <a href="download.html">Download Siegu free</a> and try it with the export.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "December 2026",
          title: "What happens to your photos if you leave Google Photos",
          body: `

            <p>Leaving Google Photos is not one action, it is three, and they do different things. Uninstalling the app only removes the app: your cloud library stays at photos.google.com and you can still open it in a browser. Turning off Backup stops new uploads from that device, but the photos already in the cloud stay there.</p>
            <p>The mistake most people make is deleting photos in the app while Backup is still on. Google Photos syncs deletions, so deleting a photo in the app can also delete the copy on your phone. If you want the cloud copies gone but the phone copies kept, turn Backup off on every device first, then use Undo backup for this device, or delete the cloud copies from photos.google.com in a browser.</p>
            <p>Deleted photos sit in Trash for about 60 days before they are gone for good, and emptying Trash frees the storage right away. Shared albums lose your photos when you delete them, and shared links stop working. The only way to remove Google Photos completely is to delete your whole Google account, which also takes Gmail, Drive and YouTube with it.</p>
            <p>The safe order is: export everything with Takeout, check the export, turn Backup off everywhere, then delete only what you mean to delete. <a href="google-photos-alternative.html">Why people leave Google Photos</a> covers the reasons, and <a href="guide-google-photos.html">the import guide</a> covers the move.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "December 2026",
          title: "How to keep your photos private without a cloud",
          body: `

            <p>Keeping photos private without a cloud comes down to one rule: the originals live on hardware you own, and nothing is uploaded to be processed. That means a photo app that works on your own disk, and a backup you control, like a second drive kept somewhere else.</p>
            <p>The part people forget is search. Cloud services find faces and places by uploading your photos to their servers and running the AI there. A local-first app does the same job on your own machine: Siegu runs face grouping and natural-language search on your device, so the smarts never leave your disk.</p>
            <p>The trade-off is honest: you own the backup job. Keep two copies of your library on two different drives, and check them now and then. What you get back is a library with no storage bill, no account that can be closed, and no company in the middle of your memories.</p>
            <p><a href="download.html">Download Siegu free</a> and point it at a folder of photos. It indexes them locally, and nothing is uploaded. If you are coming from Google Photos, <a href="guide-google-photos.html">the import guide</a> shows the way in.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'September 2026',
          title: 'Why &ldquo;private by design&rdquo; beats a privacy policy',
          body: `
            <p>Every photo service has a privacy policy. And every one of them <em>can</em> upload your photos. A policy just describes what a company may legally do with your data &mdash; it doesn't prevent anything.</p>
            <p>Private by design means there is nothing to prevent, because there's nothing to take. Siegu runs its whole pipeline &mdash; indexing, search, face recognition, captions &mdash; on your own hardware. The &ldquo;cloud&rdquo; isn't where features live; it's what we avoid. That's a small difference in marketing and a huge difference in where your memories end up.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'August 2026',
          title: 'How a search engine for one person works',
          body: `
            <p>Semantic search usually means uploading your library so a server can index it. Siegu does the same job with CLIP running locally through ONNX Runtime: describe a photo (&ldquo;sunsets at the beach&rdquo;) and it's found on your drive, not a data center.</p>
            <p>Local AI is slower per query than a warehouse of GPUs, so the app indexes in the background and answers from a pre-computed index. You get the magic without shipping your memories anywhere.</p>`,
        },
      ],
    },
    nl: {
      title: 'Siegu blog, notities over het bouwen van een private fotobibliotheek',
      description: 'Gedachten over het bouwen van een private, lokale fotobibliotheek: waarom private by design beter is dan een privacybeleid, hoe AI op je eigen apparaat werkt, en meer uit het Siegu-project.',
      hero: {
        eyebrow: 'Blog',
        title: 'Notities uit het Siegu-project',
        sub: 'Hoe het is om een private, lokale fotobibliotheek te bouwen, door degene die hem bouwt.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "december 2026",
          title: "Zo download je al je Google Photos",
          body: `

            <p>De enige officiële manier om je hele Google Photos-bibliotheek in één keer eruit te krijgen is Google Takeout. Ga naar takeout.google.com, log in op het account met je foto's, vink alles uit behalve Google Photos, en maak de export aan. Google mailt je een downloadlink zodra hij klaar is.</p>
            <p>Kies de opties die passen bij een eenmalige verhuizing: stuur de downloadlink per e-mail, eenmalig archief, zip-bestanden, en de archiefgrootte van 50 GB zodat een grote bibliotheek in minder delen wordt gesplitst. Een grote bibliotheek kan een paar minuten tot een paar dagen duren om voor te bereiden, en de link blijft ongeveer 7 dagen geldig, dus download elk deel voordat hij verloopt.</p>
            <p>Downloaden verwijdert niets van de servers van Google, dus je bibliotheek blijft staan tot je beslist wat je ermee doet. Eén waarschuwing: Takeout zet de datum die Google heeft opgeslagen in een apart JSON-bestand naast sommige foto's, dus controleer de datums na het importeren. <a href="guide-google-photos.html">Onze importhandleiding voor Google Photos</a> loopt door de hele verhuizing, datums inbegrepen.</p>
            <p>Zodra de bestanden op je schijf staan, kan Siegu ze lokaal indexeren en kun je ze doorzoeken zonder iets opnieuw te uploaden. <a href="download.html">Download Siegu gratis</a> en probeer het met de export.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "december 2026",
          title: "Wat gebeurt er met je foto's als je Google Photos verlaat",
          body: `

            <p>Google Photos verlaten is niet één actie, het zijn er drie, en ze doen verschillende dingen. De app verwijderen haalt alleen de app weg: je cloudbibliotheek blijft op photos.google.com staan en je kunt hem nog steeds in een browser openen. Back-up uitzetten stopt nieuwe uploads van dat apparaat, maar de foto's die al in de cloud staan blijven daar.</p>
            <p>De fout die de meeste mensen maken is foto's verwijderen in de app terwijl Back-up nog aan staat. Google Photos synchroniseert verwijderingen, dus een foto verwijderen in de app kan ook de kopie op je telefoon verwijderen. Als je de cloudkopieën kwijt wilt maar de telefoonkopieën wilt houden, zet dan eerst op elk apparaat Back-up uit, gebruik dan Back-up van dit apparaat ongedaan maken, of verwijder de cloudkopieën via photos.google.com in een browser.</p>
            <p>Verwijderde foto's blijven ongeveer 60 dagen in de Prullenbak voordat ze voorgoed weg zijn, en de Prullenbak legen geeft de opslag meteen vrij. Gedeelde albums verliezen je foto's als je ze verwijdert, en gedeelde links stoppen met werken. De enige manier om Google Photos helemaal te verwijderen is je hele Google-account verwijderen, en dan gaan Gmail, Drive en YouTube ook mee.</p>
            <p>De veilige volgorde is: exporteer alles met Takeout, controleer de export, zet overal Back-up uit, en verwijder dan alleen wat je echt wilt verwijderen. <a href="google-photos-alternative.html">Waarom mensen Google Photos verlaten</a> behandelt de redenen, en <a href="guide-google-photos.html">de importhandleiding</a> behandelt de verhuizing.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "december 2026",
          title: "Hoe je je foto's privé houdt zonder cloud",
          body: `

            <p>Je foto's privé houden zonder cloud komt neer op één regel: de originelen staan op hardware die van jou is, en er wordt niets geüpload om verwerkt te worden. Dat betekent een foto-app die werkt op je eigen schijf, en een back-up die je zelf beheert, zoals een tweede schijf die je ergens anders bewaart.</p>
            <p>Het deel dat mensen vergeten is zoeken. Clouddiensten vinden gezichten en plekken door je foto's naar hun servers te uploaden en de AI daar te draaien. Een lokale app doet hetzelfde werk op je eigen machine: Siegu draait gezichtsgroepering en zoeken in gewone taal op je apparaat, dus de slimheid verlaat je schijf nooit.</p>
            <p>De afweging is eerlijk: jij bent verantwoordelijk voor de back-up. Bewaar twee kopieën van je bibliotheek op twee verschillende schijven, en controleer ze af en toe. Wat je ervoor terugkrijgt is een bibliotheek zonder opslagrekening, zonder account dat gesloten kan worden, en zonder bedrijf tussen jou en je herinneringen.</p>
            <p><a href="download.html">Download Siegu gratis</a> en wijs hem naar een map met foto's. Hij indexeert ze lokaal, en er wordt niets geüpload. Kom je van Google Photos, dan laat <a href="guide-google-photos.html">de importhandleiding</a> je de weg naar binnen zien.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'september 2026',
          title: 'Waarom "private by design" beter is dan een privacybeleid',
          body: `
            <p>Elke fotoservice heeft een privacybeleid. En elke service <em>kan</em> je foto's uploaden. Een beleid beschrijft alleen wat een bedrijf wettelijk met je gegevens mag doen, het voorkomt niets.</p>
            <p>Private by design betekent dat er niets te voorkomen valt, omdat er niets te halen valt. Siegu draait de hele pijplijn, indexeren, zoeken, gezichtsherkenning, bijschriften, op je eigen hardware. De "cloud" is niet waar de functies wonen, het is wat we vermijden. Dat is een klein verschil in marketing en een groot verschil in waar je herinneringen terechtkomen.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'augustus 2026',
          title: 'Hoe een zoekmachine voor één persoon werkt',
          body: `
            <p>Semantisch zoeken betekent meestal dat je je bibliotheek uploadt zodat een server hem kan indexeren. Siegu doet hetzelfde werk met CLIP dat lokaal draait via ONNX Runtime: beschrijf een foto ("zonsondergangen op het strand") en hij wordt gevonden op je eigen schijf, niet in een datacenter.</p>
            <p>Lokale AI is per zoekopdracht trager dan een hal vol GPU's, dus de app indexeert op de achtergrond en antwoordt vanuit een vooraf berekende index. Je krijgt de magie zonder je herinneringen ergens heen te sturen.</p>`,
        },
      ],
    },
    fr: {
      title: 'Blog Siegu, notes sur la construction d\u2019une photothèque privée',
      description: 'Réflexions sur la construction d\u2019une photothèque privée et locale : pourquoi le privé par conception vaut mieux qu\u2019une politique de confidentialité, comment fonctionne l\u2019IA sur votre appareil, et plus encore, du projet Siegu.',
      hero: {
        eyebrow: 'Blog',
        title: 'Notes du projet Siegu',
        sub: 'Ce que c\u2019est de construire une photothèque privée et locale, raconté par celui qui la construit.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "décembre 2026",
          title: "Comment télécharger toutes vos photos Google Photos",
          body: `

            <p>La seule façon officielle de sortir toute votre bibliothèque Google Photos en une fois est Google Takeout. Allez sur takeout.google.com, connectez-vous au compte qui contient les photos, décochez tout sauf Google Photos, et créez l'export. Google vous envoie un lien de téléchargement par e-mail quand il est prêt.</p>
            <p>Choisissez les options adaptées à un déménagement unique : lien de téléchargement par e-mail, archive unique, fichiers zip, et une taille d'archive de 50 Go pour qu'une grosse bibliothèque soit découpée en moins de parties. Une grosse bibliothèque peut prendre de quelques minutes à quelques jours à préparer, et le lien dure environ 7 jours, alors téléchargez chaque partie avant qu'il expire.</p>
            <p>Télécharger ne supprime rien des serveurs de Google, donc votre bibliothèque reste en place jusqu'à ce que vous décidiez quoi en faire. Un avertissement : Takeout met la date stockée par Google dans un fichier JSON séparé à côté de certaines photos, alors vérifiez les dates après l'import. <a href="guide-google-photos.html">Notre guide d'import Google Photos</a> vous guide dans tout le déménagement, dates comprises.</p>
            <p>Une fois les fichiers sur votre disque, Siegu peut les indexer localement et vous pouvez les rechercher sans rien remettre en ligne. <a href="download.html">Téléchargez Siegu gratuitement</a> et essayez avec l'export.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "décembre 2026",
          title: "Que deviennent vos photos si vous quittez Google Photos",
          body: `

            <p>Quitter Google Photos n'est pas une action, c'en est trois, et elles font des choses différentes. Désinstaller l'application ne retire que l'application : votre bibliothèque cloud reste sur photos.google.com et vous pouvez toujours l'ouvrir dans un navigateur. Couper la sauvegarde arrête les nouvelles mises en ligne depuis cet appareil, mais les photos déjà dans le cloud y restent.</p>
            <p>L'erreur que la plupart des gens font est de supprimer des photos dans l'application alors que la sauvegarde est encore active. Google Photos synchronise les suppressions, donc supprimer une photo dans l'application peut aussi supprimer la copie sur votre téléphone. Si vous voulez supprimer les copies cloud mais garder les copies du téléphone, coupez d'abord la sauvegarde sur chaque appareil, puis utilisez Annuler la sauvegarde de cet appareil, ou supprimez les copies cloud depuis photos.google.com dans un navigateur.</p>
            <p>Les photos supprimées restent dans la corbeille environ 60 jours avant de disparaître pour de bon, et vider la corbeille libère le stockage tout de suite. Les albums partagés perdent vos photos quand vous les supprimez, et les liens partagés cessent de fonctionner. La seule façon de supprimer Google Photos complètement est de supprimer tout votre compte Google, ce qui emporte aussi Gmail, Drive et YouTube.</p>
            <p>L'ordre sûr est : exportez tout avec Takeout, vérifiez l'export, coupez la sauvegarde partout, puis supprimez seulement ce que vous voulez vraiment supprimer. <a href="google-photos-alternative.html">Pourquoi les gens quittent Google Photos</a> traite des raisons, et <a href="guide-google-photos.html">le guide d'import</a> traite du déménagement.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "décembre 2026",
          title: "Comment garder vos photos privées sans cloud",
          body: `

            <p>Garder vos photos privées sans cloud se résume à une règle : les originaux sont sur du matériel qui vous appartient, et rien n'est mis en ligne pour être traité. Cela veut dire une application photo qui fonctionne sur votre propre disque, et une sauvegarde que vous contrôlez, comme un second disque gardé ailleurs.</p>
            <p>La partie que les gens oublient est la recherche. Les services cloud trouvent les visages et les lieux en mettant vos photos en ligne sur leurs serveurs et en y faisant tourner l'IA. Une application locale fait le même travail sur votre propre machine : Siegu fait tourner le regroupement par visage et la recherche en langage naturel sur votre appareil, donc l'intelligence ne quitte jamais votre disque.</p>
            <p>Le compromis est honnête : la sauvegarde est votre travail. Gardez deux copies de votre bibliothèque sur deux disques différents, et vérifiez-les de temps en temps. Ce que vous gagnez en retour est une bibliothèque sans facture de stockage, sans compte qui peut être fermé, et sans entreprise entre vous et vos souvenirs.</p>
            <p><a href="download.html">Téléchargez Siegu gratuitement</a> et pointez-le vers un dossier de photos. Il les indexe localement, et rien n'est mis en ligne. Si vous venez de Google Photos, <a href="guide-google-photos.html">le guide d'import</a> vous montre le chemin.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'septembre 2026',
          title: 'Pourquoi « privé par conception » vaut mieux qu\u2019une politique de confidentialité',
          body: `
            <p>Chaque service photo a une politique de confidentialité. Et chacun d'eux <em>peut</em> mettre vos photos en ligne. Une politique décrit seulement ce qu'une entreprise peut légalement faire de vos données, elle n'empêche rien.</p>
            <p>Privé par conception, cela veut dire qu'il n'y a rien à empêcher, parce qu'il n'y a rien à prendre. Siegu fait tourner toute sa chaîne, indexation, recherche, reconnaissance faciale, légendes, sur votre propre matériel. Le « cloud » n'est pas l'endroit où vivent les fonctions, c'est ce que nous évitons. C'est une petite différence en marketing et une énorme différence pour l'endroit où finissent vos souvenirs.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'août 2026',
          title: 'Comment fonctionne un moteur de recherche pour une seule personne',
          body: `
            <p>La recherche sémantique veut généralement dire mettre votre bibliothèque en ligne pour qu'un serveur l'indexe. Siegu fait le même travail avec CLIP qui tourne localement via ONNX Runtime : décrivez une photo (« couchers de soleil à la plage ») et elle est trouvée sur votre disque, pas dans un centre de données.</p>
            <p>L'IA locale est plus lente par requête qu'un entrepôt de GPU, alors l'application indexe en arrière-plan et répond à partir d'un index pré-calculé. Vous avez la magie sans envoyer vos souvenirs ailleurs.</p>`,
        },
      ],
    },
    es: {
      title: 'Blog de Siegu, notas sobre cómo construir una fototeca privada',
      description: 'Reflexiones sobre cómo construir una fototeca privada y local: por qué lo privado por diseño es mejor que una política de privacidad, cómo funciona la IA en tu dispositivo, y más del proyecto Siegu.',
      hero: {
        eyebrow: 'Blog',
        title: 'Notas del proyecto Siegu',
        sub: 'Cómo es construir una fototeca privada y local, contado por quien la está construyendo.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "diciembre de 2026",
          title: "Cómo descargar todas tus fotos de Google Photos",
          body: `

            <p>La única forma oficial de sacar toda tu biblioteca de Google Photos de una vez es Google Takeout. Ve a takeout.google.com, inicia sesión en la cuenta con tus fotos, desmarca todo excepto Google Photos y crea la exportación. Google te envía un enlace de descarga por correo cuando está lista.</p>
            <p>Elige las opciones adecuadas para una mudanza única: enlace de descarga por correo, archivo único, archivos zip y un tamaño de archivo de 50 GB para que una biblioteca grande se divida en menos partes. Una biblioteca grande puede tardar de unos minutos a unos días en prepararse, y el enlace dura unos 7 días, así que descarga cada parte antes de que caduque.</p>
            <p>Descargar no borra nada de los servidores de Google, así que tu biblioteca se queda donde está hasta que decidas qué hacer con ella. Un aviso: Takeout pone la fecha que Google guardó en un archivo JSON aparte junto a algunas fotos, así que revisa las fechas después de importar. <a href="guide-google-photos.html">Nuestra guía de importación de Google Photos</a> te guía en toda la mudanza, fechas incluidas.</p>
            <p>Una vez que los archivos están en tu disco, Siegu puede indexarlos en local y puedes buscar en ellos sin subir nada de nuevo. <a href="download.html">Descarga Siegu gratis</a> y pruébalo con la exportación.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "diciembre de 2026",
          title: "Qué les pasa a tus fotos si dejas Google Photos",
          body: `

            <p>Dejar Google Photos no es una acción, son tres, y hacen cosas distintas. Desinstalar la app solo quita la app: tu biblioteca en la nube sigue en photos.google.com y aún puedes abrirla en un navegador. Apagar la copia de seguridad detiene las subidas nuevas desde ese dispositivo, pero las fotos que ya están en la nube se quedan allí.</p>
            <p>El error que comete la mayoría es borrar fotos en la app mientras la copia de seguridad sigue activa. Google Photos sincroniza las eliminaciones, así que borrar una foto en la app también puede borrar la copia de tu teléfono. Si quieres borrar las copias en la nube pero conservar las del teléfono, apaga primero la copia de seguridad en cada dispositivo, luego usa Deshacer copia de seguridad de este dispositivo, o borra las copias en la nube desde photos.google.com en un navegador.</p>
            <p>Las fotos borradas quedan en la papelera unos 60 días antes de desaparecer para siempre, y vaciar la papelera libera el almacenamiento de inmediato. Los álbumes compartidos pierden tus fotos cuando las borras, y los enlaces compartidos dejan de funcionar. La única forma de eliminar Google Photos por completo es borrar toda tu cuenta de Google, lo que también se lleva Gmail, Drive y YouTube.</p>
            <p>El orden seguro es: exporta todo con Takeout, revisa la exportación, apaga la copia de seguridad en todas partes y luego borra solo lo que de verdad quieres borrar. <a href="google-photos-alternative.html">Por qué la gente deja Google Photos</a> trata las razones, y <a href="guide-google-photos.html">la guía de importación</a> trata la mudanza.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "diciembre de 2026",
          title: "Cómo mantener tus fotos privadas sin nube",
          body: `

            <p>Mantener tus fotos privadas sin nube se resume en una regla: los originales están en hardware que es tuyo, y nada se sube para ser procesado. Eso significa una app de fotos que funciona en tu propio disco, y una copia de seguridad que tú controlas, como un segundo disco guardado en otro lugar.</p>
            <p>La parte que la gente olvida es la búsqueda. Los servicios en la nube encuentran rostros y lugares subiendo tus fotos a sus servidores y ejecutando la IA allí. Una app local hace el mismo trabajo en tu propia máquina: Siegu ejecuta la agrupación por rostros y la búsqueda en lenguaje natural en tu dispositivo, así que la inteligencia nunca sale de tu disco.</p>
            <p>El compromiso es honesto: la copia de seguridad es tu trabajo. Guarda dos copias de tu biblioteca en dos discos distintos, y revísalas de vez en cuando. Lo que recibes a cambio es una biblioteca sin factura de almacenamiento, sin cuenta que pueda cerrarse y sin ninguna empresa entre tú y tus recuerdos.</p>
            <p><a href="download.html">Descarga Siegu gratis</a> y apúntalo a una carpeta de fotos. Las indexa en local, y no se sube nada. Si vienes de Google Photos, <a href="guide-google-photos.html">la guía de importación</a> te muestra el camino.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'septiembre de 2026',
          title: 'Por qué "privado por diseño" es mejor que una política de privacidad',
          body: `
            <p>Cada servicio de fotos tiene una política de privacidad. Y cada uno de ellos <em>puede</em> subir tus fotos. Una política solo describe lo que una empresa puede hacer legalmente con tus datos, no impide nada.</p>
            <p>Privado por diseño significa que no hay nada que impedir, porque no hay nada que tomar. Siegu ejecuta todo su proceso, indexación, búsqueda, reconocimiento facial, descripciones, en tu propio hardware. La "nube" no es donde viven las funciones, es lo que evitamos. Es una pequeña diferencia en marketing y una gran diferencia en dónde terminan tus recuerdos.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'agosto de 2026',
          title: 'Cómo funciona un buscador para una sola persona',
          body: `
            <p>La búsqueda semántica suele significar subir tu biblioteca para que un servidor la indexe. Siegu hace el mismo trabajo con CLIP funcionando en local a través de ONNX Runtime: describe una foto ("atardeceres en la playa") y aparece en tu disco, no en un centro de datos.</p>
            <p>La IA local es más lenta por consulta que un almacén lleno de GPU, así que la aplicación indexa en segundo plano y responde desde un índice ya calculado. Tienes la magia sin enviar tus recuerdos a ningún lado.</p>`,
        },
      ],
    },
    pap: {
      title: 'Blog di Siegu, nota tokante trahamentu di un biblioteka di foto privá',
      description: 'Pensamentu tokante trahamentu di un biblioteka di foto privá i lokal: dikon privá pa diseño ta mihó ku un maneho di privasidat, kon IA riba bo mesun aparato ta traha, i mas for di e proyekto Siegu.',
      hero: {
        eyebrow: 'Blog',
        title: 'Nota di e proyekto Siegu',
        sub: 'Kon ta pa traha un biblioteka di foto privá i lokal, konta pa e persona ku ta trahando riba dje.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "desèmber 2026",
          title: "Kon pa download tur bo potrèt di Google Photos",
          body: `

            <p>E úniko manera ofisial pa saka henter bo biblioteka di Google Photos den un biahe ta Google Takeout. Bai na takeout.google.com, login den e kuenta ku bo potrètnan, kita tur kos selektá menos Google Photos, y krea e eksport. Google ta manda bo un link di download pa email ora e ta kla.</p>
            <p>Skohe e opshonnan ku ta pas pa un mudansa di un biahe: link di download pa email, un archivo so, file zip, y tamaño di archivo di 50 GB pa un biblioteka grandi wòrdu partí den ménos parti. Un biblioteka grandi por tuma di algun minüt te algun dia pa prepará, y e link ta dura mas o ménos 7 dia, pues download kada parti promé ku e kaduká.</p>
            <p>Download no ta kita nada for di server di Google, pues bo biblioteka ta keda einan te ora bo disidí kiko pa hasi kuné. Un aviso: Takeout ta pone e fecha ku Google a warda den un file JSON separá banda di algun potrèt, pues kontrolá e fechanan despues di importá. <a href="guide-google-photos.html">Nos guia di importashon di Google Photos</a> ta guia bo den henter e mudansa, fecha inkluí.</p>
            <p>Ora e filenian ta riba bo disko, Siegu por indeksá nan lokalmente y bo por buska den nan sin upload nada di nobo. <a href="download.html">Download Siegu grátis</a> y purb'é ku e eksport.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "desèmber 2026",
          title: "Kiko ta pasa ku bo potrètnan si bo laga Google Photos",
          body: `

            <p>Laga Google Photos no ta un akshon, ta tres, y nan ta hasi kos diferente. Kita e app ta kita e app so: bo biblioteka den cloud ta keda riba photos.google.com y bo por habri'é ainda den un browser. Paga Backup ta stop upload nobo for di e aparato ei, pero e potrètnan ku ta den cloud kaba ta keda einan.</p>
            <p>E fout ku mayoria hende ta hasi ta kita potrèt den e app mientras Backup ta ainda sende. Google Photos ta sinkronisá kitamentu, pues kita un potrèt den e app por kita e kopia riba bo telefòn tambe. Si bo ke kita e kopianan den cloud pero warda e kopianan riba telefòn, paga promé Backup riba kada aparato, despues usa Deshasé backup di e aparato aki, òf kita e kopianan den cloud for di photos.google.com den un browser.</p>
            <p>Potrèt kitá ta keda den Trash mas o ménos 60 dia promé ku nan disparsé pa semper, y basha Trash ta liberá e storage mesora. Album kompartí ta pèrdè bo potrètnan ora bo kita nan, y link kompartí ta stop di traha. E úniko manera pa kita Google Photos kompletamente ta kita henter bo kuenta di Google, loke ta tuma Gmail, Drive y YouTube tambe.</p>
            <p>E òrden sigur ta: eksportá tur kos ku Takeout, kontrolá e eksport, paga Backup tur kaminda, despues kita solamente loke bo ke kita di bèrdat. <a href="google-photos-alternative.html">Dikon hende ta laga Google Photos</a> ta trata e motibunan, y <a href="guide-google-photos.html">e guia di importashon</a> ta trata e mudansa.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "desèmber 2026",
          title: "Kon pa warda bo potrètnan privá sin cloud",
          body: `

            <p>Warda bo potrètnan privá sin cloud ta bini abou na un regla: e originalnan ta riba hardware ku ta di bo, y nada ta wòrdu upload pa wòrdu prosesá. Esaki ta nifiká un app di potrèt ku ta traha riba bo mes disko, y un backup ku bo ta kontrolá, manera un di dos disko wardá na un otro lugá.</p>
            <p>E parti ku hende ta lubidá ta buska. Servisio di cloud ta haña kara y lugá dor di upload bo potrètnan na nan server y kore e AI einan. Un app lokal ta hasi e mesun trabou riba bo mes mashin: Siegu ta kore agrupashon di kara y buska den lenga natural riba bo aparato, pues e inteligencia nunka ta sali for di bo disko.</p>
            <p>E kompromiso ta honesto: e backup ta bo trabou. Warda dos kopia di bo biblioteka riba dos disko diferente, y kontrolá nan de bes en kuando. Loke bo ta haña bèk ta un biblioteka sin kuenta di storage, sin kuenta ku por wòrdu será, y sin niun kompania entre bo y bo rekuerdonan.</p>
            <p><a href="download.html">Download Siegu grátis</a> y puntr'é na un folder ku potrèt. E ta indeksá nan lokalmente, y nada ta wòrdu upload. Si bo ta bini for di Google Photos, <a href="guide-google-photos.html">e guia di importashon</a> ta mustra bo e kaminda.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'sèptèmber 2026',
          title: 'Dikon "privá pa diseño" ta mihó ku un maneho di privasidat',
          body: `
            <p>Tur servisio di foto tin un maneho di privasidat. I tur di nan <em>por</em> subi bo fotonan. Un maneho ta deskribí solamente kiko un kompania por hasi legalmente ku bo datonan, e no ta prevení nada.</p>
            <p>Privá pa diseño ta nifiká ku no tin nada pa prevení, pasobra no tin nada pa tuma. Siegu ta kore su proseso kompleto, indeksashon, búskeda, rekonosementu di kara, deskripshon, riba bo mesun aparato. E "nubia" no ta kaminda e funkshonnan ta biba, ta loke nos ta evitá. Ta un diferensia chikitu den merkadeo i un diferensia grandi den kaminda bo rekuerdonan ta kaba.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'ougùstùs 2026',
          title: 'Kon un motor di búskeda pa un persona so ta traha',
          body: `
            <p>Búskeda semántiko generalmente ta nifiká subi bo biblioteka pa un server indeks'é. Siegu ta hasi e mesun trabou ku CLIP ta kore lokal via ONNX Runtime: deskribí un foto ("solo ta baha na playa") i e ta haña riba bo disk, no den un sentro di dato.</p>
            <p>IA lokal ta mas lento pa kada búskeda ku un depósito yen di GPU, p'esei e aplikashon ta indeksa den fondo i ta kontestá for di un índise ku a keda kalkulá adelanta. Bo ta haña e magia sin manda bo rekuerdonan ningun kaminda.</p>`,
        },
      ],
    },
    de: {
      title: 'Siegu Blog, Notizen zum Bau einer privaten Fotobibliothek',
      description: 'Gedanken zum Bau einer privaten, lokalen Fotobibliothek: warum privat by design besser ist als eine Datenschutzerklärung, wie KI auf deinem eigenen Gerät funktioniert, und mehr aus dem Siegu-Projekt.',
      hero: {
        eyebrow: 'Blog',
        title: 'Notizen aus dem Siegu-Projekt',
        sub: 'Wie es ist, eine private, lokale Fotobibliothek zu bauen, erzählt von der Person, die sie baut.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "Dezember 2026",
          title: "So lädst du alle deine Google Photos herunter",
          body: `

            <p>Der einzige offizielle Weg, deine gesamte Google Photos Bibliothek auf einmal herauszuholen, ist Google Takeout. Geh zu takeout.google.com, melde dich bei dem Konto an, das deine Fotos enthält, hebe die Auswahl bei allem außer Google Photos auf und erstelle den Export. Google schickt dir einen Download-Link per E-Mail, sobald er fertig ist.</p>
            <p>Wähle die Optionen, die zu einem einmaligen Umzug passen: Download-Link per E-Mail, einmaliges Archiv, Zip-Dateien und eine Archivgröße von 50 GB, damit eine große Bibliothek in weniger Teile aufgeteilt wird. Eine große Bibliothek kann ein paar Minuten bis ein paar Tage zur Vorbereitung brauchen, und der Link hält etwa 7 Tage, also lade jeden Teil herunter, bevor er abläuft.</p>
            <p>Herunterladen löscht nichts von Googles Servern, also bleibt deine Bibliothek, bis du entscheidest, was du damit machst. Ein Hinweis: Takeout legt das Datum, das Google gespeichert hat, in eine separate JSON-Datei neben manche Fotos, also prüfe die Daten nach dem Import. <a href="guide-google-photos.html">Unsere Importanleitung für Google Photos</a> führt durch den ganzen Umzug, Daten eingeschlossen.</p>
            <p>Sobald die Dateien auf deiner Festplatte sind, kann Siegu sie lokal indexieren und du kannst sie durchsuchen, ohne etwas erneut hochzuladen. <a href="download.html">Lade Siegu kostenlos herunter</a> und probiere es mit dem Export.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "Dezember 2026",
          title: "Was mit deinen Fotos passiert, wenn du Google Photos verlässt",
          body: `

            <p>Google Photos zu verlassen ist nicht eine Aktion, es sind drei, und sie tun verschiedene Dinge. Die App zu deinstallieren entfernt nur die App: deine Cloud-Bibliothek bleibt auf photos.google.com und du kannst sie weiterhin im Browser öffnen. Backup auszuschalten stoppt neue Uploads von diesem Gerät, aber die Fotos, die schon in der Cloud sind, bleiben dort.</p>
            <p>Der Fehler, den die meisten machen, ist, Fotos in der App zu löschen, während Backup noch an ist. Google Photos synchronisiert Löschungen, also kann das Löschen eines Fotos in der App auch die Kopie auf deinem Telefon löschen. Wenn du die Cloud-Kopien loswerden, aber die Telefonkopien behalten willst, schalte zuerst auf jedem Gerät Backup aus, nutze dann Backup für dieses Gerät rückgängig machen, oder lösche die Cloud-Kopien über photos.google.com im Browser.</p>
            <p>Gelöschte Fotos bleiben etwa 60 Tage im Papierkorb, bevor sie für immer weg sind, und den Papierkorb zu leeren gibt den Speicher sofort frei. Geteilte Alben verlieren deine Fotos, wenn du sie löschst, und geteilte Links funktionieren nicht mehr. Der einzige Weg, Google Photos vollständig zu entfernen, ist, dein ganzes Google-Konto zu löschen, was auch Gmail, Drive und YouTube mitnimmt.</p>
            <p>Die sichere Reihenfolge ist: exportiere alles mit Takeout, prüfe den Export, schalte überall Backup aus und lösche dann nur, was du wirklich löschen willst. <a href="google-photos-alternative.html">Warum Menschen Google Photos verlassen</a> behandelt die Gründe, und <a href="guide-google-photos.html">die Importanleitung</a> behandelt den Umzug.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "Dezember 2026",
          title: "Wie du deine Fotos ohne Cloud privat hältst",
          body: `

            <p>Deine Fotos ohne Cloud privat zu halten, läuft auf eine Regel hinaus: Die Originale liegen auf Hardware, die dir gehört, und nichts wird hochgeladen, um verarbeitet zu werden. Das heißt eine Foto-App, die auf deiner eigenen Festplatte läuft, und ein Backup, das du kontrollierst, wie eine zweite Festplatte, die woanders liegt.</p>
            <p>Der Teil, den Menschen vergessen, ist die Suche. Cloud-Dienste finden Gesichter und Orte, indem sie deine Fotos auf ihre Server laden und die KI dort laufen lassen. Eine lokale App macht dieselbe Arbeit auf deiner eigenen Maschine: Siegu lässt Gesichtsgruppierung und Suche in natürlicher Sprache auf deinem Gerät laufen, also verlässt die Intelligenz deine Festplatte nie.</p>
            <p>Der Kompromiss ist ehrlich: Das Backup ist deine Aufgabe. Halte zwei Kopien deiner Bibliothek auf zwei verschiedenen Festplatten, und prüfe sie ab und zu. Was du dafür bekommst, ist eine Bibliothek ohne Speicherrechnung, ohne Konto, das geschlossen werden kann, und ohne Firma zwischen dir und deinen Erinnerungen.</p>
            <p><a href="download.html">Lade Siegu kostenlos herunter</a> und zeige auf einen Ordner mit Fotos. Sie indexiert sie lokal, und nichts wird hochgeladen. Wenn du von Google Photos kommst, zeigt dir <a href="guide-google-photos.html">die Importanleitung</a> den Weg hinein.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'September 2026',
          title: 'Warum „privat by design“ besser ist als eine Datenschutzerklärung',
          body: `
            <p>Jeder Fotodienst hat eine Datenschutzerklärung. Und jeder von ihnen <em>kann</em> deine Fotos hochladen. Eine Erklärung beschreibt nur, was ein Unternehmen rechtlich mit deinen Daten tun darf, sie verhindert nichts.</p>
            <p>Privat by design heißt, es gibt nichts zu verhindern, weil es nichts zu holen gibt. Siegu betreibt seine gesamte Pipeline, Indexierung, Suche, Gesichtserkennung, Bildunterschriften, auf deiner eigenen Hardware. Die „Cloud“ ist nicht der Ort, an dem die Funktionen leben, sie ist das, was wir vermeiden. Das ist ein kleiner Unterschied im Marketing und ein großer Unterschied darin, wo deine Erinnerungen landen.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'August 2026',
          title: 'Wie eine Suchmaschine für eine Person funktioniert',
          body: `
            <p>Semantische Suche heißt normalerweise, die Bibliothek hochzuladen, damit ein Server sie indexiert. Siegu erledigt dieselbe Aufgabe mit CLIP, das lokal über ONNX Runtime läuft: Beschreibe ein Foto („Sonnenuntergänge am Strand“) und es wird auf deiner Festplatte gefunden, nicht in einem Rechenzentrum.</p>
            <p>Lokale KI ist pro Anfrage langsamer als eine Halle voller GPUs, also indexiert die App im Hintergrund und antwortet aus einem vorberechneten Index. Du bekommst die Magie, ohne deine Erinnerungen irgendwohin zu schicken.</p>`,
        },
      ],
    },
    it: {
      title: 'Blog di Siegu, note sulla costruzione di una fototeca privata',
      description: 'Riflessioni sulla costruzione di una fototeca privata e locale: perché il privato per progettazione è meglio di un\u2019informativa sulla privacy, come funziona l\u2019IA sul tuo dispositivo, e altro ancora dal progetto Siegu.',
      hero: {
        eyebrow: 'Blog',
        title: 'Note dal progetto Siegu',
        sub: 'Com\u2019è costruire una fototeca privata e locale, raccontato da chi la sta costruendo.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "dicembre 2026",
          title: "Come scaricare tutte le tue foto di Google Photos",
          body: `

            <p>L'unico modo ufficiale per tirare fuori tutta la tua libreria di Google Photos in una volta è Google Takeout. Vai su takeout.google.com, accedi all'account con le tue foto, deseleziona tutto tranne Google Photos e crea l'esportazione. Google ti manda un link per il download via e-mail quando è pronto.</p>
            <p>Scegli le opzioni adatte a un trasloco unico: link per il download via e-mail, archivio unico, file zip e una dimensione di archivio di 50 GB così una libreria grande viene divisa in meno parti. Una libreria grande può richiedere da pochi minuti a qualche giorno per essere preparata, e il link dura circa 7 giorni, quindi scarica ogni parte prima che scada.</p>
            <p>Scaricare non cancella niente dai server di Google, quindi la tua libreria resta dov'è finché non decidi cosa farne. Un avvertimento: Takeout mette la data salvata da Google in un file JSON separato accanto ad alcune foto, quindi controlla le date dopo l'importazione. <a href="guide-google-photos.html">La nostra guida all'importazione da Google Photos</a> ti accompagna in tutto il trasloco, date comprese.</p>
            <p>Una volta che i file sono sul tuo disco, Siegu può indicizzarli in locale e puoi cercarli senza caricare niente di nuovo. <a href="download.html">Scarica Siegu gratis</a> e provalo con l'esportazione.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "dicembre 2026",
          title: "Cosa succede alle tue foto se lasci Google Photos",
          body: `

            <p>Lasciare Google Photos non è un'azione, sono tre, e fanno cose diverse. Disinstallare l'app toglie solo l'app: la tua libreria nel cloud resta su photos.google.com e puoi ancora aprirla in un browser. Spegnere il backup ferma i nuovi caricamenti da quel dispositivo, ma le foto già nel cloud restano lì.</p>
            <p>L'errore che fanno quasi tutti è cancellare foto nell'app mentre il backup è ancora attivo. Google Photos sincronizza le cancellazioni, quindi cancellare una foto nell'app può cancellare anche la copia sul tuo telefono. Se vuoi cancellare le copie nel cloud ma tenere quelle sul telefono, spegni prima il backup su ogni dispositivo, poi usa Annulla il backup di questo dispositivo, oppure cancella le copie nel cloud da photos.google.com in un browser.</p>
            <p>Le foto cancellate restano nel cestino circa 60 giorni prima di sparire per sempre, e svuotare il cestino libera subito lo spazio. Gli album condivisi perdono le tue foto quando le cancelli, e i link condivisi smettono di funzionare. L'unico modo per rimuovere Google Photos del tutto è cancellare l'intero account Google, che porta via anche Gmail, Drive e YouTube.</p>
            <p>L'ordine sicuro è: esporta tutto con Takeout, controlla l'esportazione, spegni il backup ovunque, poi cancella solo quello che vuoi davvero cancellare. <a href="google-photos-alternative.html">Perché le persone lasciano Google Photos</a> tratta i motivi, e <a href="guide-google-photos.html">la guida all'importazione</a> tratta il trasloco.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "dicembre 2026",
          title: "Come tenere le tue foto private senza cloud",
          body: `

            <p>Tenere le tue foto private senza cloud si riduce a una regola: gli originali sono su hardware che ti appartiene, e niente viene caricato per essere elaborato. Vuol dire un'app di foto che funziona sul tuo disco, e un backup che controlli tu, come un secondo disco tenuto da un'altra parte.</p>
            <p>La parte che la gente dimentica è la ricerca. I servizi cloud trovano volti e luoghi caricando le tue foto sui loro server e facendo girare l'IA lì. Un'app locale fa lo stesso lavoro sulla tua macchina: Siegu fa girare il raggruppamento per volti e la ricerca in linguaggio naturale sul tuo dispositivo, quindi l'intelligenza non lascia mai il tuo disco.</p>
            <p>Il compromesso è onesto: il backup è il tuo lavoro. Tieni due copie della tua libreria su due dischi diversi, e controllale ogni tanto. Quello che ottieni in cambio è una libreria senza bolletta di archiviazione, senza account che può essere chiuso, e senza nessuna azienda tra te e i tuoi ricordi.</p>
            <p><a href="download.html">Scarica Siegu gratis</a> e puntalo a una cartella di foto. Le indicizza in locale, e non viene caricato niente. Se vieni da Google Photos, <a href="guide-google-photos.html">la guida all'importazione</a> ti mostra la strada.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'settembre 2026',
          title: 'Perché "privato per progettazione" è meglio di un\u2019informativa sulla privacy',
          body: `
            <p>Ogni servizio fotografico ha un'informativa sulla privacy. E ognuno di loro <em>può</em> caricare le tue foto. Un'informativa descrive solo ciò che un'azienda può fare legalmente con i tuoi dati, non impedisce nulla.</p>
            <p>Privato per progettazione significa che non c'è nulla da impedire, perché non c'è nulla da prendere. Siegu esegue tutta la sua pipeline, indicizzazione, ricerca, riconoscimento facciale, didascalie, sul tuo hardware. Il "cloud" non è il luogo in cui vivono le funzioni, è ciò che evitiamo. È una piccola differenza nel marketing e una grande differenza nel luogo in cui finiscono i tuoi ricordi.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'agosto 2026',
          title: 'Come funziona un motore di ricerca per una sola persona',
          body: `
            <p>La ricerca semantica di solito significa caricare la tua libreria perché un server la indicizzi. Siegu fa lo stesso lavoro con CLIP che gira in locale tramite ONNX Runtime: descrivi una foto ("tramonti in spiaggia") e viene trovata sul tuo disco, non in un data center.</p>
            <p>L'IA locale è più lenta per query di un magazzino pieno di GPU, quindi l'app indicizza in background e risponde da un indice pre-calcolato. Hai la magia senza spedire i tuoi ricordi da nessuna parte.</p>`,
        },
      ],
    },
    pt: {
      title: 'Blog do Siegu, notas sobre a construção de uma fototeca privada',
      description: 'Reflexões sobre a construção de uma fototeca privada e local: porque o privado por design é melhor do que uma política de privacidade, como funciona a IA no teu dispositivo, e mais do projeto Siegu.',
      hero: {
        eyebrow: 'Blog',
        title: 'Notas do projeto Siegu',
        sub: 'Como é construir uma fototeca privada e local, contado por quem a está a construir.',
      },
      posts: [
        {
          id: "download-all-google-photos",
          date: '2026-12-11',
          label: "dezembro de 2026",
          title: "Como descarregar todas as tuas fotos do Google Photos",
          body: `

            <p>A única forma oficial de tirar toda a tua biblioteca do Google Photos de uma vez é o Google Takeout. Vai a takeout.google.com, inicia sessão na conta com as tuas fotos, desmarca tudo exceto o Google Photos e cria a exportação. A Google envia-te um link de descarga por e-mail quando está pronta.</p>
            <p>Escolhe as opções certas para uma mudança única: link de descarga por e-mail, arquivo único, ficheiros zip e um tamanho de arquivo de 50 GB para uma biblioteca grande ser dividida em menos partes. Uma biblioteca grande pode levar de alguns minutos a alguns dias a preparar, e o link dura cerca de 7 dias, por isso descarrega cada parte antes de expirar.</p>
            <p>Descarregar não apaga nada dos servidores da Google, por isso a tua biblioteca fica onde está até decidires o que fazer com ela. Um aviso: o Takeout põe a data que a Google guardou num ficheiro JSON separado ao lado de algumas fotos, por isso verifica as datas depois de importar. <a href="guide-google-photos.html">O nosso guia de importação do Google Photos</a> acompanha-te em toda a mudança, datas incluídas.</p>
            <p>Assim que os ficheiros estão no teu disco, o Siegu pode indexá-los localmente e podes pesquisar neles sem carregar nada de novo. <a href="download.html">Descarrega o Siegu grátis</a> e experimenta com a exportação.</p>`,
        },
        {
          id: "what-happens-if-you-leave-google-photos",
          date: '2026-12-11',
          label: "dezembro de 2026",
          title: "O que acontece às tuas fotos se deixares o Google Photos",
          body: `

            <p>Deixar o Google Photos não é uma ação, são três, e fazem coisas diferentes. Desinstalar a app só tira a app: a tua biblioteca na nuvem fica em photos.google.com e ainda a podes abrir num navegador. Desligar a cópia de segurança interrompe os novos carregamentos desse dispositivo, mas as fotos que já estão na nuvem ficam lá.</p>
            <p>O erro que quase toda a gente comete é apagar fotos na app enquanto a cópia de segurança ainda está ligada. O Google Photos sincroniza as eliminações, por isso apagar uma foto na app também pode apagar a cópia no teu telemóvel. Se queres apagar as cópias na nuvem mas ficar com as do telemóvel, desliga primeiro a cópia de segurança em cada dispositivo, depois usa Anular cópia de segurança deste dispositivo, ou apaga as cópias na nuvem a partir de photos.google.com num navegador.</p>
            <p>As fotos apagadas ficam no lixo cerca de 60 dias antes de desaparecerem para sempre, e esvaziar o lixo liberta o armazenamento logo. Os álbuns partilhados perdem as tuas fotos quando as apagas, e os links partilhados deixam de funcionar. A única forma de remover o Google Photos por completo é apagar toda a tua conta Google, o que também leva o Gmail, o Drive e o YouTube.</p>
            <p>A ordem segura é: exporta tudo com o Takeout, verifica a exportação, desliga a cópia de segurança em todo o lado e depois apaga só o que queres mesmo apagar. <a href="google-photos-alternative.html">Porque é que as pessoas deixam o Google Photos</a> trata das razões, e <a href="guide-google-photos.html">o guia de importação</a> trata da mudança.</p>`,
        },
        {
          id: "keep-photos-private-without-cloud",
          date: '2026-12-11',
          label: "dezembro de 2026",
          title: "Como manter as tuas fotos privadas sem nuvem",
          body: `

            <p>Manter as tuas fotos privadas sem nuvem resume-se a uma regra: os originais estão em hardware que é teu, e nada é carregado para ser processado. Isso significa uma app de fotos que funciona no teu próprio disco, e uma cópia de segurança que tu controlas, como um segundo disco guardado noutro lugar.</p>
            <p>A parte que as pessoas esquecem é a pesquisa. Os serviços na nuvem encontram rostos e lugares ao carregar as tuas fotos para os seus servidores e ao correr a IA lá. Uma app local faz o mesmo trabalho na tua própria máquina: o Siegu corre o agrupamento por rostos e a pesquisa em linguagem natural no teu dispositivo, por isso a inteligência nunca sai do teu disco.</p>
            <p>O compromisso é honesto: a cópia de segurança é o teu trabalho. Guarda duas cópias da tua biblioteca em dois discos diferentes, e verifica-as de vez em quando. O que recebes em troca é uma biblioteca sem fatura de armazenamento, sem conta que possa ser fechada, e sem nenhuma empresa entre ti e as tuas memórias.</p>
            <p><a href="download.html">Descarrega o Siegu grátis</a> e aponta-o para uma pasta de fotos. Ele indexa-as localmente, e nada é carregado. Se vens do Google Photos, <a href="guide-google-photos.html">o guia de importação</a> mostra-te o caminho.</p>`,
        },
        {
          id: 'private-by-design',
          date: '2026-09-01',
          label: 'setembro de 2026',
          title: 'Porque "privado por design" é melhor do que uma política de privacidade',
          body: `
            <p>Todos os serviços de fotos têm uma política de privacidade. E todos eles <em>podem</em> carregar as tuas fotos. Uma política só descreve o que uma empresa pode fazer legalmente com os teus dados, não impede nada.</p>
            <p>Privado por design significa que não há nada a impedir, porque não há nada para tirar. O Siegu executa todo o seu processo, indexação, pesquisa, reconhecimento facial, legendas, no teu próprio hardware. A "nuvem" não é onde as funções vivem, é o que evitamos. É uma pequena diferença em marketing e uma grande diferença no lugar onde as tuas memórias acabam.</p>`,
        },
        {
          id: 'search-engine-for-one-person',
          date: '2026-08-01',
          label: 'agosto de 2026',
          title: 'Como funciona um motor de busca para uma só pessoa',
          body: `
            <p>A pesquisa semântica normalmente significa carregar a tua biblioteca para um servidor a indexar. O Siegu faz o mesmo trabalho com o CLIP a correr localmente através do ONNX Runtime: descreve uma foto ("pores do sol na praia") e ela é encontrada no teu disco, não num centro de dados.</p>
            <p>A IA local é mais lenta por pesquisa do que um armazém cheio de GPU, por isso a aplicação indexa em segundo plano e responde a partir de um índice pré-calculado. Tens a magia sem enviar as tuas memórias para lado nenhum.</p>`,
        },
      ],
    },
  },  'compare.html': {
    en: {
      title: 'Siegu vs Google Photos — a private, local-first alternative',
      description: 'Google Photos scans and stores your memories on Google servers. Siegu keeps your photos and the AI that organizes them on your device — private, offline-capable, and open source.',
      hero: {
        eyebrow: 'Private alternative to Google Photos',
        title: 'Siegu vs Google Photos',
        sub: 'Both organize your life in photos. Siegu keeps everything on your device — private, searchable, and yours. No cloud, no ads, no training on your memories.',
      },
      introTitle: 'Why people leave Google Photos',
      introParas: [
        'Google Photos stores your library on Google&rsquo;s servers, shows ads in some experiences, and its AI features process your photos in Google&rsquo;s cloud. Leaving the service means exporting thousands of files you never fully controlled. Siegu flips that: your photos and the AI that organizes them both run on your device.',
      ],
      glanceTitle: 'At a glance',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Where your photos live', 'Google servers', 'Only on your device'],
        ['Offline search', 'Limited', 'Full on-device AI search'],
        ['Ads / data mining', 'Yes', 'Never'],
        ['AI that knows your library', 'Runs in Google&rsquo;s cloud', 'Runs locally, privately'],
        ['Free storage limit', '15&nbsp;GB (shared)', 'Unlimited, your disk'],
        ['Export / lock-in', 'Takeout required', 'Files stay local'],
        ['Open source', 'No', 'Yes'],
      ],
      bulletsTitle: 'What you get instead',
      bullets: [
        { strong: 'Private by design.', text: 'Nothing is uploaded, ever. Not photos, not faces, not your search history.' },
        { strong: 'Search that understands you.', text: 'Ask in natural language and get answers from your own library &mdash; computed on your hardware.' },
        { strong: 'Yours to keep.', text: 'The app is open source and your library never leaves your drive. There is no service to cancel.' },
      ],
      closing: 'Curious? <a href="pricing.html">See the plans</a> or <a href="download.html">download Siegu for free</a>. Also comparing self-hosted options? <a href="compare-immich.html">Read Siegu vs Immich</a>.',
    },
    nl: {
      title: 'Siegu vs Google Photos, een private, lokaal alternatief',
      description: 'Google Photos scant je herinneringen en bewaart ze op de servers van Google. Siegu houdt je foto\u2019s en de AI die ze organiseert op je eigen apparaat, privé, offline te gebruiken en open source.',
      hero: {
        eyebrow: 'Privé alternatief voor Google Photos',
        title: 'Siegu vs Google Photos',
        sub: 'Beide organiseren je leven in foto\u2019s. Siegu houdt alles op je eigen apparaat, privé, doorzoekbaar en van jou. Geen cloud, geen advertenties, geen training op je herinneringen.',
      },
      introTitle: 'Waarom mensen Google Photos verlaten',
      introParas: [
        'Google Photos bewaart je bibliotheek op de servers van Google, toont advertenties in sommige ervaringen en zijn AI-functies verwerken je foto\u2019s in de cloud van Google. De dienst verlaten betekent duizenden bestanden exporteren die je nooit echt in handen had. Siegu draait het om: je foto\u2019s en de AI die ze organiseert draaien allebei op je eigen apparaat.',
      ],
      glanceTitle: 'In één oogopslag',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Waar je foto\u2019s wonen', 'Servers van Google', 'Alleen op je eigen apparaat'],
        ['Offline zoeken', 'Beperkt', 'Volledige AI-zoekfunctie op je apparaat'],
        ['Advertenties / dataverzameling', 'Ja', 'Nooit'],
        ['AI die je bibliotheek kent', 'Draait in de cloud van Google', 'Draait lokaal, privé'],
        ['Gratis opslaglimiet', '15 GB (gedeeld)', 'Onbeperkt, je eigen schijf'],
        ['Export / vastzitten', 'Takeout nodig', 'Bestanden blijven lokaal'],
        ['Open source', 'Nee', 'Ja'],
      ],
      bulletsTitle: 'Wat je ervoor terugkrijgt',
      bullets: [
        { strong: 'Privé by design.', text: 'Er wordt nooit iets geüpload. Geen foto\u2019s, geen gezichten, geen zoekgeschiedenis.' },
        { strong: 'Zoeken dat je begrijpt.', text: 'Vraag in gewone taal en krijg antwoorden uit je eigen bibliotheek, berekend op je eigen hardware.' },
        { strong: 'Van jou om te houden.', text: 'De app is open source en je bibliotheek verlaat je schijf nooit. Er is geen dienst om op te zeggen.' },
      ],
      closing: 'Nieuwsgierig? <a href="pricing.html">Bekijk de plannen</a> of <a href="download.html">download Siegu gratis</a>. Vergelijk je ook zelfgehoste opties? <a href="compare-immich.html">Lees Siegu vs Immich</a>.',
    },
    fr: {
      title: 'Siegu contre Google Photos, une alternative privée et locale',
      description: 'Google Photos analyse et stocke vos souvenirs sur les serveurs de Google. Siegu garde vos photos et l\u2019IA qui les organise sur votre appareil, privé, utilisable hors ligne et open source.',
      hero: {
        eyebrow: 'Alternative privée à Google Photos',
        title: 'Siegu contre Google Photos',
        sub: 'Les deux organisent votre vie en photos. Siegu garde tout sur votre appareil, privé, consultable et à vous. Pas de cloud, pas de publicités, pas d\u2019entraînement sur vos souvenirs.',
      },
      introTitle: 'Pourquoi les gens quittent Google Photos',
      introParas: [
        'Google Photos stocke votre bibliothèque sur les serveurs de Google, affiche des publicités dans certaines expériences et ses fonctions d\u2019IA traitent vos photos dans le cloud de Google. Quitter le service veut dire exporter des milliers de fichiers que vous n\u2019avez jamais vraiment contrôlés. Siegu inverse la logique : vos photos et l\u2019IA qui les organise tournent toutes les deux sur votre appareil.',
      ],
      glanceTitle: 'En un coup d\u2019œil',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Où vivent vos photos', 'Serveurs de Google', 'Uniquement sur votre appareil'],
        ['Recherche hors ligne', 'Limitée', 'Recherche IA complète sur votre appareil'],
        ['Publicités / collecte de données', 'Oui', 'Jamais'],
        ['L\u2019IA qui connaît votre bibliothèque', 'Tourne dans le cloud de Google', 'Tourne localement, en privé'],
        ['Limite de stockage gratuit', '15 Go (partagés)', 'Illimité, votre disque'],
        ['Export / verrouillage', 'Takeout requis', 'Les fichiers restent locaux'],
        ['Open source', 'Non', 'Oui'],
      ],
      bulletsTitle: 'Ce que vous obtenez à la place',
      bullets: [
        { strong: 'Privé par conception.', text: 'Rien n\u2019est jamais mis en ligne. Ni photos, ni visages, ni historique de recherche.' },
        { strong: 'Une recherche qui vous comprend.', text: 'Demandez en langage naturel et obtenez des réponses de votre propre bibliothèque, calculées sur votre matériel.' },
        { strong: 'À vous pour de bon.', text: 'L\u2019application est open source et votre bibliothèque ne quitte jamais votre disque. Il n\u2019y a aucun service à résilier.' },
      ],
      closing: 'Curieux ? <a href="pricing.html">Voyez les formules</a> ou <a href="download.html">téléchargez Siegu gratuitement</a>. Vous comparez aussi les options auto-hébergées ? <a href="compare-immich.html">Lisez Siegu contre Immich</a>.',
    },
    es: {
      title: 'Siegu contra Google Photos, una alternativa privada y local',
      description: 'Google Photos escanea y guarda tus recuerdos en los servidores de Google. Siegu mantiene tus fotos y la IA que las organiza en tu dispositivo, privado, sin conexión y de código abierto.',
      hero: {
        eyebrow: 'Alternativa privada a Google Photos',
        title: 'Siegu contra Google Photos',
        sub: 'Ambas organizan tu vida en fotos. Siegu lo mantiene todo en tu dispositivo, privado, con búsqueda y tuyo. Sin nube, sin anuncios, sin entrenar con tus recuerdos.',
      },
      introTitle: 'Por qué la gente deja Google Photos',
      introParas: [
        'Google Photos guarda tu biblioteca en los servidores de Google, muestra anuncios en algunas experiencias y sus funciones de IA procesan tus fotos en la nube de Google. Dejar el servicio significa exportar miles de archivos que nunca controlaste del todo. Siegu le da la vuelta: tus fotos y la IA que las organiza funcionan en tu dispositivo.',
      ],
      glanceTitle: 'De un vistazo',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Dónde viven tus fotos', 'Servidores de Google', 'Solo en tu dispositivo'],
        ['Búsqueda sin conexión', 'Limitada', 'Búsqueda completa con IA en tu dispositivo'],
        ['Anuncios / minería de datos', 'Sí', 'Nunca'],
        ['La IA que conoce tu biblioteca', 'Funciona en la nube de Google', 'Funciona en local, en privado'],
        ['Límite de almacenamiento gratis', '15 GB (compartidos)', 'Ilimitado, tu disco'],
        ['Exportación / dependencia', 'Requiere Takeout', 'Los archivos se quedan en local'],
        ['Código abierto', 'No', 'Sí'],
      ],
      bulletsTitle: 'Lo que obtienes a cambio',
      bullets: [
        { strong: 'Privado por diseño.', text: 'Nunca se sube nada. Ni fotos, ni caras, ni tu historial de búsqueda.' },
        { strong: 'Una búsqueda que te entiende.', text: 'Pregunta en lenguaje natural y obtén respuestas de tu propia biblioteca, calculadas en tu hardware.' },
        { strong: 'Tuyo para siempre.', text: 'La aplicación es de código abierto y tu biblioteca nunca sale de tu disco. No hay servicio que cancelar.' },
      ],
      closing: '¿Tienes curiosidad? <a href="pricing.html">Mira los planes</a> o <a href="download.html">descarga Siegu gratis</a>. ¿También comparas opciones autoalojadas? <a href="compare-immich.html">Lee Siegu contra Immich</a>.',
    },
    pap: {
      title: 'Siegu kontra Google Photos, un alternativa privá i lokal',
      description: 'Google Photos ta skèn i warda bo rekuerdonan riba server di Google. Siegu ta tene bo fotonan i e IA ku ta organisá nan riba bo mesun aparato, privá, por usa sin internet i di kódigo habrí.',
      hero: {
        eyebrow: 'Alternativa privá pa Google Photos',
        title: 'Siegu kontra Google Photos',
        sub: 'Tur dos ta organisá bo bida den foto. Siegu ta tene tur kos riba bo mesun aparato, privá, por buska den dje i di bo. Sin nubia, sin propaganda, sin entrená ku bo rekuerdonan.',
      },
      introTitle: 'Dikon hende ta laga Google Photos',
      introParas: [
        'Google Photos ta warda bo biblioteka riba server di Google, ta mustra propaganda den algun eksperensia i su funkshonnan di IA ta prosesá bo fotonan den nubia di Google. Laga e servisio ta nifiká eksportá miles di fail ku bo nunka a kontrolá di bèrdat. Siegu ta bir\u2019é: bo fotonan i e IA ku ta organisá nan tur dos ta kore riba bo mesun aparato.',
      ],
      glanceTitle: 'Na un bista',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Kaminda bo fotonan ta biba', 'Server di Google', 'Solamente riba bo mesun aparato'],
        ['Búskeda sin internet', 'Limitá', 'Búskeda kompleto ku IA riba bo aparato'],
        ['Propaganda / kolekshon di dato', 'Sí', 'Nunka'],
        ['E IA ku konosé bo biblioteka', 'Ta kore den nubia di Google', 'Ta kore lokal, privá'],
        ['Límite di almasenahe grátis', '15 GB (kompartí)', 'Ilimitá, bo disk'],
        ['Eksportashon / pegá', 'Mester Takeout', 'Failnan ta keda lokal'],
        ['Kódigo habrí', 'No', 'Sí'],
      ],
      bulletsTitle: 'Kiko bo ta haña na kambio',
      bullets: [
        { strong: 'Privá pa diseño.', text: 'Nada nunka ta subi. Ni foto, ni kara, ni bo historia di búskeda.' },
        { strong: 'Un búskeda ku ta komprendé bo.', text: 'Puntra den lengahe normal i haña kontesta for di bo mesun biblioteka, kalkulá riba bo hardware.' },
        { strong: 'Di bo pa keda.', text: 'E aplikashon ta di kódigo habrí i bo biblioteka nunka ta sali for di bo disk. No tin servisio pa kanselá.' },
      ],
      closing: 'Kurioso? <a href="pricing.html">Wak e plannan</a> òf <a href="download.html">download Siegu grátis</a>. Bo ta kompará opshonnan ku bo mes ta host tambe? <a href="compare-immich.html">Lesa Siegu kontra Immich</a>.',
    },
    de: {
      title: 'Siegu gegen Google Photos, eine private Alternative, lokal auf deinem Gerät',
      description: 'Google Photos scannt deine Erinnerungen und speichert sie auf Googles Servern. Siegu behält deine Fotos und die KI, die sie organisiert, auf deinem Gerät, privat, offline nutzbar und Open Source.',
      hero: {
        eyebrow: 'Private Alternative zu Google Photos',
        title: 'Siegu gegen Google Photos',
        sub: 'Beide organisieren dein Leben in Fotos. Siegu behält alles auf deinem Gerät, privat, durchsuchbar und deins. Keine Cloud, keine Werbung, kein Training mit deinen Erinnerungen.',
      },
      introTitle: 'Warum Menschen Google Photos verlassen',
      introParas: [
        'Google Photos speichert deine Bibliothek auf Googles Servern, zeigt in manchen Bereichen Werbung, und seine KI-Funktionen verarbeiten deine Fotos in Googles Cloud. Den Dienst zu verlassen heißt, tausende Dateien zu exportieren, die du nie wirklich kontrolliert hast. Siegu dreht das um: Deine Fotos und die KI, die sie organisiert, laufen beide auf deinem Gerät.',
      ],
      glanceTitle: 'Auf einen Blick',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Wo deine Fotos leben', 'Google-Server', 'Nur auf deinem Gerät'],
        ['Offline-Suche', 'Eingeschränkt', 'Vollständige KI-Suche auf deinem Gerät'],
        ['Werbung / Datensammlung', 'Ja', 'Nie'],
        ['KI, die deine Bibliothek kennt', 'Läuft in Googles Cloud', 'Läuft lokal, privat'],
        ['Kostenloses Speicherlimit', '15 GB (geteilt)', 'Unbegrenzt, deine Festplatte'],
        ['Export / Bindung', 'Takeout erforderlich', 'Dateien bleiben lokal'],
        ['Open Source', 'Nein', 'Ja'],
      ],
      bulletsTitle: 'Was du stattdessen bekommst',
      bullets: [
        { strong: 'Privat by design.', text: 'Es wird nie etwas hochgeladen. Keine Fotos, keine Gesichter, keine Suchhistorie.' },
        { strong: 'Suche, die dich versteht.', text: 'Frag in natürlicher Sprache und erhalte Antworten aus deiner eigenen Bibliothek, berechnet auf deiner Hardware.' },
        { strong: 'Deins für immer.', text: 'Die App ist Open Source und deine Bibliothek verlässt deine Festplatte nie. Es gibt keinen Dienst zu kündigen.' },
      ],
      closing: 'Neugierig? <a href="pricing.html">Sieh dir die Tarife an</a> oder <a href="download.html">lade Siegu kostenlos herunter</a>. Vergleichst du auch selbst gehostete Optionen? <a href="compare-immich.html">Lies Siegu gegen Immich</a>.',
    },
    it: {
      title: 'Siegu contro Google Photos, un\u2019alternativa privata e locale',
      description: 'Google Photos scansiona e archivia i tuoi ricordi sui server di Google. Siegu tiene le tue foto e l\u2019IA che le organizza sul tuo dispositivo, privato, utilizzabile offline e open source.',
      hero: {
        eyebrow: 'Alternativa privata a Google Photos',
        title: 'Siegu contro Google Photos',
        sub: 'Entrambi organizzano la tua vita in foto. Siegu tiene tutto sul tuo dispositivo, privato, ricercabile e tuo. Niente cloud, niente pubblicità, niente addestramento sui tuoi ricordi.',
      },
      introTitle: 'Perché le persone lasciano Google Photos',
      introParas: [
        'Google Photos archivia la tua libreria sui server di Google, mostra pubblicità in alcune esperienze e le sue funzioni di IA elaborano le tue foto nel cloud di Google. Lasciare il servizio significa esportare migliaia di file che non hai mai veramente controllato. Siegu ribalta la situazione: le tue foto e l\u2019IA che le organizza girano entrambe sul tuo dispositivo.',
      ],
      glanceTitle: 'In sintesi',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Dove vivono le tue foto', 'Server di Google', 'Solo sul tuo dispositivo'],
        ['Ricerca offline', 'Limitata', 'Ricerca IA completa sul tuo dispositivo'],
        ['Pubblicità / raccolta dati', 'Sì', 'Mai'],
        ['L\u2019IA che conosce la tua libreria', 'Gira nel cloud di Google', 'Gira in locale, in privato'],
        ['Limite di archiviazione gratuita', '15 GB (condivisi)', 'Illimitato, il tuo disco'],
        ['Esportazione / vincolo', 'Serve Takeout', 'I file restano in locale'],
        ['Open source', 'No', 'Sì'],
      ],
      bulletsTitle: 'Cosa ottieni invece',
      bullets: [
        { strong: 'Privato per progettazione.', text: 'Non viene mai caricato nulla. Né foto, né volti, né cronologia di ricerca.' },
        { strong: 'Una ricerca che ti capisce.', text: 'Chiedi in linguaggio naturale e ottieni risposte dalla tua libreria, calcolate sul tuo hardware.' },
        { strong: 'Tuo per sempre.', text: 'L\u2019app è open source e la tua libreria non lascia mai il tuo disco. Non c\u2019è nessun servizio da disdire.' },
      ],
      closing: 'Curioso? <a href="pricing.html">Guarda i piani</a> o <a href="download.html">scarica Siegu gratis</a>. Stai confrontando anche opzioni self-hosted? <a href="compare-immich.html">Leggi Siegu contro Immich</a>.',
    },
    pt: {
      title: 'Siegu contra o Google Photos, uma alternativa privada e local',
      description: 'O Google Photos analisa e guarda as tuas memórias nos servidores da Google. O Siegu mantém as tuas fotos e a IA que as organiza no teu dispositivo, privado, offline e de código aberto.',
      hero: {
        eyebrow: 'Alternativa privada ao Google Photos',
        title: 'Siegu contra o Google Photos',
        sub: 'Ambos organizam a tua vida em fotos. O Siegu mantém tudo no teu dispositivo, privado, pesquisável e teu. Sem nuvem, sem anúncios, sem treinar com as tuas memórias.',
      },
      introTitle: 'Porque as pessoas deixam o Google Photos',
      introParas: [
        'O Google Photos guarda a tua biblioteca nos servidores da Google, mostra anúncios em algumas experiências e as suas funções de IA processam as tuas fotos na nuvem da Google. Deixar o serviço significa exportar milhares de ficheiros que nunca controlaste verdadeiramente. O Siegu inverte isto: as tuas fotos e a IA que as organiza funcionam ambas no teu dispositivo.',
      ],
      glanceTitle: 'Num relance',
      tableHead: ['Google Photos', 'Siegu'],
      tableRows: [
        ['Onde vivem as tuas fotos', 'Servidores da Google', 'Só no teu dispositivo'],
        ['Pesquisa offline', 'Limitada', 'Pesquisa completa com IA no teu dispositivo'],
        ['Anúncios / recolha de dados', 'Sim', 'Nunca'],
        ['A IA que conhece a tua biblioteca', 'Corre na nuvem da Google', 'Corre localmente, em privado'],
        ['Limite de armazenamento grátis', '15 GB (partilhados)', 'Ilimitado, o teu disco'],
        ['Exportação / dependência', 'Requer o Takeout', 'Os ficheiros ficam em local'],
        ['Código aberto', 'Não', 'Sim'],
      ],
      bulletsTitle: 'O que recebes em troca',
      bullets: [
        { strong: 'Privado por design.', text: 'Nunca se carrega nada. Nem fotos, nem caras, nem o teu histórico de pesquisa.' },
        { strong: 'Uma pesquisa que te entende.', text: 'Pergunta em linguagem natural e obtém respostas da tua própria biblioteca, calculadas no teu hardware.' },
        { strong: 'Teu para sempre.', text: 'A aplicação é de código aberto e a tua biblioteca nunca sai do teu disco. Não há serviço para cancelar.' },
      ],
      closing: 'Curioso? <a href="pricing.html">Vê os planos</a> ou <a href="download.html">descarrega o Siegu grátis</a>. Também estás a comparar opções autoalojadas? <a href="compare-immich.html">Lê Siegu contra o Immich</a>.',
    },
  },
  'compare-immich.html': {
    en: {
      title: 'Siegu vs Immich, a private photo library with no server to run',
      description: 'Immich is a good self-hosted photo manager, if you want to run a server. Siegu keeps your photos and the AI that organizes them on your own device, with no Docker, no server, and nothing to maintain.',
      introTitle: 'The short version',
      introParas: [
        'Immich is a good self-hosted photo manager. If you like running a server, it is a solid choice: it looks and feels a lot like Google Photos, with phone backup, face recognition, and smart search, all on hardware you own. The catch is the server itself. You install it with Docker Compose, you keep it updated, you back it up, and it has to be running whenever you want your photos.',
        'Siegu is for people who want the same private library without the server. You install the app on your Windows PC or Linux machine, and that is the whole setup. A Mac build is coming soon. The AI that organizes and searches your photos runs on your device, your library lives on your disk, and there is nothing to keep running.',
      ],
      glanceTitle: 'At a glance',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Where your photos live', 'On your server', 'Only on your device'],
        ['Setup', 'Docker Compose, four services to run', 'Install the app'],
        ['Machine that must stay on', 'Yes, your server', 'No, just the device with the app'],
        ['Mobile apps', 'iOS and Android', 'Android, iOS coming soon'],
        ['Face recognition and smart search', 'Runs on your server', 'Runs on your device'],
        ['Storage limit', 'Your server disk', 'Your disk'],
        ['Maintenance', 'Updates, backups, and looking after a server', 'Update the app when you want'],
        ['Works offline', 'On your home network, yes', 'Yes, the library is on your device'],
        ['Open source', 'Yes', 'Yes'],
      ],
      bulletsTitle: 'Which one fits you',
      bullets: [
        { strong: 'Pick Immich if you enjoy running a server.', text: 'You get a Google Photos style experience on your own hardware, and you are comfortable with Docker, updates, and backups. Start at <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Pick Siegu if you want no server at all.', text: 'One app on your own machine, private search and face grouping on your device, and nothing to keep running. Your photos never leave your disk unless you choose to share them.' },
      ],
      closing: 'Curious? <a href="pricing.html">See the plans</a> or <a href="download.html">download Siegu for free</a>. Also see <a href="compare.html">Siegu vs Google Photos</a>.',
    },
    nl: {
      title: 'Siegu vs Immich, een private fotobibliotheek zonder server',
      description: 'Immich is een goede zelfgehoste fotomanager, als je een server wilt draaien. Siegu houdt je foto\u2019s en de AI die ze organiseert op je eigen apparaat, zonder Docker, zonder server en zonder onderhoud.',
      introTitle: 'De korte versie',
      introParas: [
        'Immich is een goede zelfgehoste fotomanager. Als je graag een server draait, is het een prima keuze: het ziet eruit en voelt als Google Photos, met telefoonbackup, gezichtsherkenning en slim zoeken, allemaal op hardware die van jou is. De adder zit in de server zelf. Je installeert hem met Docker Compose, je houdt hem up-to-date, je maakt back-ups, en hij moet draaien wanneer je je foto\u2019s wilt zien.',
        'Siegu is voor mensen die dezelfde private bibliotheek willen zonder server. Je installeert de app op je Windows-pc of Linuxmachine, en dat is de hele installatie. Een Mac-versie komt eraan. De AI die je foto\u2019s organiseert en doorzoekt draait op je eigen apparaat, je bibliotheek staat op je eigen schijf, en er hoeft niets te blijven draaien.',
      ],
      glanceTitle: 'In één oogopslag',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Waar je foto\u2019s wonen', 'Op je server', 'Alleen op je eigen apparaat'],
        ['Installatie', 'Docker Compose, vier services om te draaien', 'Installeer de app'],
        ['Machine die aan moet blijven', 'Ja, je server', 'Nee, alleen het apparaat met de app'],
        ['Mobiele apps', 'iOS en Android', 'Android, iOS komt binnenkort'],
        ['Gezichtsherkenning en slim zoeken', 'Draait op je server', 'Draait op je eigen apparaat'],
        ['Opslaglimiet', 'De schijf van je server', 'Je eigen schijf'],
        ['Onderhoud', 'Updates, back-ups en zorgen voor een server', 'Update de app wanneer je wilt'],
        ['Werkt offline', 'Op je thuisnetwerk, ja', 'Ja, de bibliotheek staat op je apparaat'],
        ['Open source', 'Ja', 'Ja'],
      ],
      bulletsTitle: 'Welke past bij jou',
      bullets: [
        { strong: 'Kies Immich als je graag een server draait.', text: 'Je krijgt een Google Photos-achtige ervaring op je eigen hardware, en je bent vertrouwd met Docker, updates en back-ups. Begin op <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Kies Siegu als je helemaal geen server wilt.', text: 'Eén app op je eigen machine, privé zoeken en gezichtsgroepering op je apparaat, en niets dat moet blijven draaien. Je foto\u2019s verlaten je schijf nooit, tenzij je ze zelf deelt.' },
      ],
      closing: 'Nieuwsgierig? <a href="pricing.html">Bekijk de plannen</a> of <a href="download.html">download Siegu gratis</a>. Zie ook <a href="compare.html">Siegu vs Google Photos</a>.',
    },
    fr: {
      title: 'Siegu contre Immich, une photothèque privée sans serveur à gérer',
      description: 'Immich est un bon gestionnaire de photos auto-hébergé, si vous voulez gérer un serveur. Siegu garde vos photos et l\u2019IA qui les organise sur votre propre appareil, sans Docker, sans serveur et sans rien à entretenir.',
      introTitle: 'En résumé',
      introParas: [
        'Immich est un bon gestionnaire de photos auto-hébergé. Si vous aimez gérer un serveur, c\u2019est un choix solide : il ressemble beaucoup à Google Photos, avec la sauvegarde du téléphone, la reconnaissance faciale et la recherche intelligente, le tout sur votre propre matériel. Le hic, c\u2019est le serveur lui-même. Vous l\u2019installez avec Docker Compose, vous le gardez à jour, vous le sauvegardez, et il doit tourner dès que vous voulez vos photos.',
        'Siegu est fait pour ceux qui veulent la même bibliothèque privée sans serveur. Vous installez l\u2019application sur votre PC Windows ou votre machine Linux, et c\u2019est toute l\u2019installation. Une version Mac arrive bientôt. L\u2019IA qui organise et recherche vos photos tourne sur votre appareil, votre bibliothèque vit sur votre disque, et rien ne doit rester en marche.',
      ],
      glanceTitle: 'En un coup d\u2019œil',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Où vivent vos photos', 'Sur votre serveur', 'Uniquement sur votre appareil'],
        ['Installation', 'Docker Compose, quatre services à faire tourner', 'Installez l\u2019application'],
        ['Machine qui doit rester allumée', 'Oui, votre serveur', 'Non, juste l\u2019appareil avec l\u2019application'],
        ['Applications mobiles', 'iOS et Android', 'Android, iOS bientôt disponible'],
        ['Reconnaissance faciale et recherche intelligente', 'Tourne sur votre serveur', 'Tourne sur votre appareil'],
        ['Limite de stockage', 'Le disque de votre serveur', 'Votre disque'],
        ['Maintenance', 'Mises à jour, sauvegardes et entretien d\u2019un serveur', 'Mettez l\u2019application à jour quand vous voulez'],
        ['Fonctionne hors ligne', 'Sur votre réseau domestique, oui', 'Oui, la bibliothèque est sur votre appareil'],
        ['Open source', 'Oui', 'Oui'],
      ],
      bulletsTitle: 'Lequel vous convient',
      bullets: [
        { strong: 'Choisissez Immich si vous aimez gérer un serveur.', text: 'Vous obtenez une expérience façon Google Photos sur votre propre matériel, et vous êtes à l\u2019aise avec Docker, les mises à jour et les sauvegardes. Commencez sur <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Choisissez Siegu si vous ne voulez aucun serveur.', text: 'Une seule application sur votre machine, recherche privée et regroupement par visage sur votre appareil, et rien à laisser tourner. Vos photos ne quittent jamais votre disque, sauf si vous choisissez de les partager.' },
      ],
      closing: 'Curieux ? <a href="pricing.html">Voyez les formules</a> ou <a href="download.html">téléchargez Siegu gratuitement</a>. Voyez aussi <a href="compare.html">Siegu contre Google Photos</a>.',
    },
    es: {
      title: 'Siegu contra Immich, una fototeca privada sin servidor que mantener',
      description: 'Immich es un buen gestor de fotos autoalojado, si quieres mantener un servidor. Siegu mantiene tus fotos y la IA que las organiza en tu propio dispositivo, sin Docker, sin servidor y sin nada que mantener.',
      introTitle: 'La versión corta',
      introParas: [
        'Immich es un buen gestor de fotos autoalojado. Si te gusta mantener un servidor, es una buena opción: se parece mucho a Google Photos, con copia de seguridad del teléfono, reconocimiento facial y búsqueda inteligente, todo en tu propio hardware. El problema es el servidor en sí. Lo instalas con Docker Compose, lo mantienes actualizado, haces copias de seguridad, y tiene que estar funcionando siempre que quieras ver tus fotos.',
        'Siegu es para quienes quieren la misma biblioteca privada sin servidor. Instalas la aplicación en tu PC con Windows o máquina Linux, y esa es toda la instalación. Una versión para Mac llegará pronto. La IA que organiza y busca tus fotos funciona en tu dispositivo, tu biblioteca vive en tu disco, y no hay nada que mantener encendido.',
      ],
      glanceTitle: 'De un vistazo',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Dónde viven tus fotos', 'En tu servidor', 'Solo en tu dispositivo'],
        ['Instalación', 'Docker Compose, cuatro servicios que mantener', 'Instala la aplicación'],
        ['Máquina que debe estar encendida', 'Sí, tu servidor', 'No, solo el dispositivo con la aplicación'],
        ['Aplicaciones móviles', 'iOS y Android', 'Android, iOS próximamente'],
        ['Reconocimiento facial y búsqueda inteligente', 'Funciona en tu servidor', 'Funciona en tu dispositivo'],
        ['Límite de almacenamiento', 'El disco de tu servidor', 'Tu disco'],
        ['Mantenimiento', 'Actualizaciones, copias de seguridad y cuidar un servidor', 'Actualiza la aplicación cuando quieras'],
        ['Funciona sin conexión', 'En tu red doméstica, sí', 'Sí, la biblioteca está en tu dispositivo'],
        ['Código abierto', 'Sí', 'Sí'],
      ],
      bulletsTitle: 'Cuál te conviene',
      bullets: [
        { strong: 'Elige Immich si te gusta mantener un servidor.', text: 'Obtienes una experiencia estilo Google Photos en tu propio hardware, y te sientes cómodo con Docker, actualizaciones y copias de seguridad. Empieza en <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Elige Siegu si no quieres ningún servidor.', text: 'Una aplicación en tu propia máquina, búsqueda privada y agrupación por rostros en tu dispositivo, y nada que mantener encendido. Tus fotos nunca salen de tu disco a menos que elijas compartirlas.' },
      ],
      closing: '¿Tienes curiosidad? <a href="pricing.html">Mira los planes</a> o <a href="download.html">descarga Siegu gratis</a>. Mira también <a href="compare.html">Siegu contra Google Photos</a>.',
    },
    pap: {
      title: 'Siegu kontra Immich, un biblioteka di foto privá sin server pa mantené',
      description: 'Immich ta un bon mènager di foto ku bo mes ta host, si bo ke mantené un server. Siegu ta tene bo fotonan i e IA ku ta organisá nan riba bo mesun aparato, sin Docker, sin server i sin nada pa mantené.',
      introTitle: 'E vershon kòrtiku',
      introParas: [
        'Immich ta un bon mènager di foto ku bo mes ta host. Si bo gusta mantené un server, e ta un bon opshon: e ta parse hopi na Google Photos, ku backup di telefòn, rekonosementu di kara i búskeda inteligente, tur riba hardware ku ta di bo. E problema ta e server mes. Bo ta instal\u2019é ku Docker Compose, bo ta ten\u2019é na dia, bo ta hasi backup, i e mester ta kore tur ora ku bo ke wak bo fotonan.',
        'Siegu ta pa hende ku ke e mesun biblioteka privá sin server. Bo ta instalá e aplikashon riba bo PC di Windows òf mashin di Linux, i esei ta tur e instalashon. Un vershon pa Mac ta yegando pronto. E IA ku ta organisá i buska bo fotonan ta kore riba bo aparato, bo biblioteka ta biba riba bo disk, i no tin nada ku mester keda kore.',
      ],
      glanceTitle: 'Na un bista',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Kaminda bo fotonan ta biba', 'Riba bo server', 'Solamente riba bo mesun aparato'],
        ['Instalashon', 'Docker Compose, kuater servisio pa kore', 'Instalá e aplikashon'],
        ['Mashin ku mester keda sendí', 'Sí, bo server', 'No, solamente e aparato ku e aplikashon'],
        ['Aplikashon mobil', 'iOS i Android', 'Android, iOS ta biniendo'],
        ['Rekonosementu di kara i búskeda inteligente', 'Ta kore riba bo server', 'Ta kore riba bo aparato'],
        ['Límite di almasenahe', 'Disk di bo server', 'Bo disk'],
        ['Mantenshon', 'Update, backup i kuido di un server', 'Update e aplikashon ora bo ke'],
        ['Ta traha sin internet', 'Riba bo red di kas, sí', 'Sí, e biblioteka ta riba bo aparato'],
        ['Kódigo habrí', 'Sí', 'Sí'],
      ],
      bulletsTitle: 'Kua ta pas bo',
      bullets: [
        { strong: 'Skohe Immich si bo gusta mantené un server.', text: 'Bo ta haña un eksperensia estilo Google Photos riba bo mesun hardware, i bo ta komfortabel ku Docker, update i backup. Kuminsá na <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Skohe Siegu si bo no ke niun server.', text: 'Un aplikashon riba bo mesun mashin, búskeda privá i agrupashon di kara riba bo aparato, i nada ku mester keda kore. Bo fotonan nunka ta sali for di bo disk, a menos ku bo skohe pa kompartí nan.' },
      ],
      closing: 'Kurioso? <a href="pricing.html">Wak e plannan</a> òf <a href="download.html">download Siegu grátis</a>. Wak tambe <a href="compare.html">Siegu kontra Google Photos</a>.',
    },
    de: {
      title: 'Siegu gegen Immich, eine private Fotobibliothek ohne Server',
      description: 'Immich ist ein guter selbst gehosteter Fotomanager, wenn du einen Server betreiben willst. Siegu behält deine Fotos und die KI, die sie organisiert, auf deinem eigenen Gerät, ohne Docker, ohne Server und ohne etwas zu warten.',
      introTitle: 'Die Kurzversion',
      introParas: [
        'Immich ist ein guter selbst gehosteter Fotomanager. Wenn du gern einen Server betreibst, ist er eine gute Wahl: Er sieht aus und fühlt sich an wie Google Photos, mit Telefonsicherung, Gesichtserkennung und intelligenter Suche, alles auf deiner eigenen Hardware. Der Haken ist der Server selbst. Du installierst ihn mit Docker Compose, hältst ihn aktuell, sicherst ihn, und er muss laufen, wann immer du deine Fotos sehen willst.',
        'Siegu ist für Menschen, die dieselbe private Bibliothek ohne Server wollen. Du installierst die App auf deinem Windows-PC oder Linux-Rechner, und das ist die ganze Einrichtung. Eine Mac-Version kommt bald. Die KI, die deine Fotos organisiert und durchsucht, läuft auf deinem Gerät, deine Bibliothek liegt auf deiner Festplatte, und nichts muss weiterlaufen.',
      ],
      glanceTitle: 'Auf einen Blick',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Wo deine Fotos leben', 'Auf deinem Server', 'Nur auf deinem Gerät'],
        ['Einrichtung', 'Docker Compose, vier Dienste im Betrieb', 'App installieren'],
        ['Maschine, die anbleiben muss', 'Ja, dein Server', 'Nein, nur das Gerät mit der App'],
        ['Mobile Apps', 'iOS und Android', 'Android, iOS kommt bald'],
        ['Gesichtserkennung und intelligente Suche', 'Läuft auf deinem Server', 'Läuft auf deinem Gerät'],
        ['Speicherlimit', 'Die Festplatte deines Servers', 'Deine Festplatte'],
        ['Wartung', 'Updates, Backups und die Pflege eines Servers', 'App aktualisieren, wann du willst'],
        ['Funktioniert offline', 'Im Heimnetz, ja', 'Ja, die Bibliothek liegt auf deinem Gerät'],
        ['Open Source', 'Ja', 'Ja'],
      ],
      bulletsTitle: 'Welcher passt zu dir',
      bullets: [
        { strong: 'Nimm Immich, wenn du gern einen Server betreibst.', text: 'Du bekommst ein Google-Photos-artiges Erlebnis auf deiner eigenen Hardware und bist vertraut mit Docker, Updates und Backups. Starte auf <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Nimm Siegu, wenn du gar keinen Server willst.', text: 'Eine App auf deinem eigenen Rechner, private Suche und Gesichtsgruppierung auf deinem Gerät, und nichts muss weiterlaufen. Deine Fotos verlassen deine Festplatte nie, es sei denn, du entscheidest dich, sie zu teilen.' },
      ],
      closing: 'Neugierig? <a href="pricing.html">Sieh dir die Tarife an</a> oder <a href="download.html">lade Siegu kostenlos herunter</a>. Sieh dir auch <a href="compare.html">Siegu gegen Google Photos</a> an.',
    },
    it: {
      title: 'Siegu contro Immich, una fototeca privata senza server da gestire',
      description: 'Immich è un buon gestore di foto self-hosted, se vuoi gestire un server. Siegu tiene le tue foto e l\u2019IA che le organizza sul tuo dispositivo, senza Docker, senza server e senza niente da mantenere.',
      introTitle: 'In breve',
      introParas: [
        'Immich è un buon gestore di foto self-hosted. Se ti piace gestire un server, è una scelta solida: assomiglia molto a Google Photos, con backup del telefono, riconoscimento facciale e ricerca intelligente, tutto sul tuo hardware. Il problema è il server stesso. Lo installi con Docker Compose, lo tieni aggiornato, fai backup, e deve essere in funzione ogni volta che vuoi le tue foto.',
        'Siegu è per chi vuole la stessa libreria privata senza server. Installi l\u2019app sul tuo PC Windows o macchina Linux, e questa è tutta l\u2019installazione. Una versione per Mac sta arrivando. L\u2019IA che organizza e cerca le tue foto gira sul tuo dispositivo, la tua libreria vive sul tuo disco, e non c\u2019è niente da tenere acceso.',
      ],
      glanceTitle: 'In sintesi',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Dove vivono le tue foto', 'Sul tuo server', 'Solo sul tuo dispositivo'],
        ['Installazione', 'Docker Compose, quattro servizi da far girare', 'Installa l\u2019app'],
        ['Macchina che deve restare accesa', 'Sì, il tuo server', 'No, solo il dispositivo con l\u2019app'],
        ['App mobili', 'iOS e Android', 'Android, iOS in arrivo'],
        ['Riconoscimento facciale e ricerca intelligente', 'Gira sul tuo server', 'Gira sul tuo dispositivo'],
        ['Limite di archiviazione', 'Il disco del tuo server', 'Il tuo disco'],
        ['Manutenzione', 'Aggiornamenti, backup e cura di un server', 'Aggiorna l\u2019app quando vuoi'],
        ['Funziona offline', 'Sulla tua rete domestica, sì', 'Sì, la libreria è sul tuo dispositivo'],
        ['Open source', 'Sì', 'Sì'],
      ],
      bulletsTitle: 'Quale fa per te',
      bullets: [
        { strong: 'Scegli Immich se ti piace gestire un server.', text: 'Ottieni un\u2019esperienza in stile Google Photos sul tuo hardware, e sei a tuo agio con Docker, aggiornamenti e backup. Inizia su <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Scegli Siegu se non vuoi nessun server.', text: 'Un\u2019app sulla tua macchina, ricerca privata e raggruppamento per volti sul tuo dispositivo, e niente da tenere acceso. Le tue foto non lasciano mai il tuo disco, a meno che tu scelga di condividerle.' },
      ],
      closing: 'Curioso? <a href="pricing.html">Guarda i piani</a> o <a href="download.html">scarica Siegu gratis</a>. Guarda anche <a href="compare.html">Siegu contro Google Photos</a>.',
    },
    pt: {
      title: 'Siegu contra o Immich, uma fototeca privada sem servidor para manter',
      description: 'O Immich é um bom gestor de fotos autoalojado, se quiseres manter um servidor. O Siegu mantém as tuas fotos e a IA que as organiza no teu próprio dispositivo, sem Docker, sem servidor e sem nada para manter.',
      introTitle: 'A versão curta',
      introParas: [
        'O Immich é um bom gestor de fotos autoalojado. Se gostas de manter um servidor, é uma boa escolha: parece-se muito com o Google Photos, com cópia de segurança do telemóvel, reconhecimento facial e pesquisa inteligente, tudo no teu próprio hardware. O problema é o próprio servidor. Instalas com o Docker Compose, manténs atualizado, fazes cópias de segurança, e tem de estar a funcionar sempre que quiseres ver as tuas fotos.',
        'O Siegu é para quem quer a mesma biblioteca privada sem servidor. Instalas a aplicação no teu PC com Windows ou máquina Linux, e essa é toda a instalação. Uma versão para Mac está a caminho. A IA que organiza e pesquisa as tuas fotos corre no teu dispositivo, a tua biblioteca vive no teu disco, e não há nada que precise de ficar a correr.',
      ],
      glanceTitle: 'Num relance',
      tableHead: ['Immich', 'Siegu'],
      tableRows: [
        ['Onde vivem as tuas fotos', 'No teu servidor', 'Só no teu dispositivo'],
        ['Instalação', 'Docker Compose, quatro serviços a correr', 'Instala a aplicação'],
        ['Máquina que tem de ficar ligada', 'Sim, o teu servidor', 'Não, só o dispositivo com a aplicação'],
        ['Aplicações móveis', 'iOS e Android', 'Android, iOS em breve'],
        ['Reconhecimento facial e pesquisa inteligente', 'Corre no teu servidor', 'Corre no teu dispositivo'],
        ['Limite de armazenamento', 'O disco do teu servidor', 'O teu disco'],
        ['Manutenção', 'Atualizações, cópias de segurança e cuidar de um servidor', 'Atualiza a aplicação quando quiseres'],
        ['Funciona offline', 'Na tua rede doméstica, sim', 'Sim, a biblioteca está no teu dispositivo'],
        ['Código aberto', 'Sim', 'Sim'],
      ],
      bulletsTitle: 'Qual serve para ti',
      bullets: [
        { strong: 'Escolhe o Immich se gostas de manter um servidor.', text: 'Tens uma experiência ao estilo do Google Photos no teu próprio hardware, e sentes-te à vontade com Docker, atualizações e cópias de segurança. Começa em <a href="https://immich.app" target="_blank" rel="noopener">immich.app</a>.' },
        { strong: 'Escolhe o Siegu se não queres nenhum servidor.', text: 'Uma aplicação na tua própria máquina, pesquisa privada e agrupamento por rostos no teu dispositivo, e nada que precise de ficar a correr. As tuas fotos nunca saem do teu disco, a menos que escolhas partilhá-las.' },
      ],
      closing: 'Curioso? <a href="pricing.html">Vê os planos</a> ou <a href="download.html">descarrega o Siegu grátis</a>. Vê também <a href="compare.html">Siegu contra o Google Photos</a>.',
    },
  },
  'guide-google-photos.html': {
    en: {
      title: 'Import from Google Photos into Siegu — private, offline, on-device',
      description: 'Step-by-step guide to move your photos from Google Photos to Siegu with Google Takeout. Your library and the AI that organizes it stay on your device.',
      hero: {
        eyebrow: 'Guide',
        title: 'Import from Google Photos into Siegu',
        sub: 'A private, offline way to leave Google Photos. Export with Google Takeout, import into Siegu, and let on-device AI organize and index everything on your own machine. Nothing is uploaded.',
      },
      steps: [
        { h: '1. Export your library', paras: ['Go to <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, deselect all products, then re-select <strong>Google Photos</strong>. Choose an archive size that fits your connection and export.'] },
        { h: '2. Download and extract', paras: ['Google emails you one or more archives (ZIP or TGZ). Download them all and extract them into a folder on the machine where Siegu lives.'] },
        { h: '3. Install Siegu', paras: ['Grab the free Siegu app for Windows or Linux. It works offline and never uploads your photos. On a Mac? Join the macOS waitlist and we will email you when it launches.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Download Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Try the live demo</a>'] },
        { h: '4. Import the extracted folder', paras: ['In Siegu, import an existing library and point it at the extracted Takeout folder. Takeout keeps your media in folders such as <code>Photos from 2020</code> plus an <code>Albums</code> folder &mdash; you can import the whole extract or individual folders.'] },
        { h: '5. Let on-device AI do the rest', paras: ['Siegu deduplicates, organizes and indexes your photos for AI search &mdash; all on your device, even offline. Once it\'s in and double-checked, you can delete the cloud originals from Google Photos.'] },
      ],
      note: {
        strong: 'Imported from iCloud?',
        text: 'The same import flow works: download your iCloud library, then import the folder into Siegu. The processing still happens locally and privately.',
      },
      takeoutNote: { strong: "Heads up: Takeout dates can be off.", text: "Google Takeout sometimes gets the dates wrong on some photos. The date Google stored can sit in a separate JSON file next to the photo instead of inside it, so some apps show the day you exported instead of the day the photo was taken. That is how Google's export works, not something Siegu does." },
      closing: 'Keep your memories &mdash; ditch the cloud. See how Siegu\'s <a href="docs.html#security-privacy">security model</a> keeps everything on your machine, or read the <a href="compare.html">full comparison with Google Photos</a>. Coming from Apple Photos on a Mac instead? <a href="guide-apple-photos.html">Read the Apple Photos import guide</a>.',
      howto: {
        name: 'How to move your photos from Google Photos to Siegu',
        description: 'A private, offline way to leave Google Photos: export with Takeout, import into Siegu, and process everything on your own device.',
        steps: [
          { name: 'Export from Google Photos', text: 'Go to takeout.google.com, deselect all products, then choose Google Photos and export your library.' },
          { name: 'Download and extract your archives', text: 'Google emails you ZIP or TGZ archives. Download them and extract into a local folder.' },
          { name: 'Install Siegu', text: 'Download Siegu for Windows or Linux. It is free and works entirely offline.' },
          { name: 'Import the extracted folder', text: 'In Siegu, import an existing library and select the extracted Google Takeout folder (or individual folders).' },
          { name: 'Let on-device AI do the rest', text: 'Siegu deduplicates, organizes and indexes your photos for AI search — all on your machine, nothing uploaded.' },
        ],
      },
    },
    nl: {
      title: 'Importeer van Google Photos naar Siegu, privé, offline en op je eigen apparaat',
      description: 'Stapsgewijze handleiding om je foto\u2019s van Google Photos naar Siegu te verhuizen met Google Takeout. Je bibliotheek en de AI die hem organiseert blijven op je eigen apparaat.',
      hero: {
        eyebrow: 'Handleiding',
        title: 'Importeren van Google Photos naar Siegu',
        sub: 'Een private, offline manier om Google Photos te verlaten. Exporteer met Google Takeout, importeer in Siegu en laat AI op je apparaat alles organiseren en indexeren op je eigen machine. Er wordt niets geüpload.',
      },
      steps: [
        { h: '1. Exporteer je bibliotheek', paras: ['Ga naar <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, deselecteer alle producten en selecteer daarna opnieuw <strong>Google Photos</strong>. Kies een archiefgrootte die past bij je verbinding en exporteer.'] },
        { h: '2. Download en pak uit', paras: ['Google mailt je een of meer archieven (ZIP of TGZ). Download ze allemaal en pak ze uit in een map op de machine waar Siegu staat.'] },
        { h: '3. Installeer Siegu', paras: ['Haal de gratis Siegu-app voor Windows of Linux. Hij werkt offline en uploadt je foto\u2019s nooit. Op een Mac? Schrijf je in voor de macOS-wachtlijst en we mailen je zodra hij er is.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Download Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Probeer de live demo</a>'] },
        { h: '4. Importeer de uitgepakte map', paras: ['Importeer in Siegu een bestaande bibliotheek en wijs naar de uitgepakte Takeout-map. Takeout bewaart je media in mappen zoals <code>Photos from 2020</code> plus een map <code>Albums</code>. Je kunt de hele export importeren of losse mappen.'] },
        { h: '5. Laat AI op je apparaat de rest doen', paras: ['Siegu ontdubbelt, organiseert en indexeert je foto\u2019s voor AI-zoeken, allemaal op je eigen apparaat, zelfs offline. Zodra alles erin zit en dubbel gecontroleerd is, kun je de cloudoriginelen uit Google Photos verwijderen.'] },
      ],
      note: {
        strong: 'Geïmporteerd vanuit iCloud?',
        text: 'Dezelfde import werkt: download je iCloud-bibliotheek en importeer daarna de map in Siegu. De verwerking gebeurt nog steeds lokaal en privé.',
      },
      takeoutNote: { strong: "Let op: datums na een Takeout-export kunnen afwijken.", text: "Google Takeout zet de datums van sommige foto's soms verkeerd. De datum die Google bewaarde kan in een apart JSON-bestand naast de foto zitten in plaats van erin, waardoor sommige apps de dag tonen waarop je exporteerde in plaats van de dag waarop de foto is genomen. Zo werkt de export van Google, het ligt niet aan Siegu." },
      closing: 'Bewaar je herinneringen en laat de cloud achter je. Zie hoe het <a href="docs.html#security-privacy">beveiligingsmodel</a> van Siegu alles op je machine houdt, of lees de <a href="compare.html">volledige vergelijking met Google Photos</a>. Kom je liever van Apple Photos op een Mac? <a href="guide-apple-photos.html">Lees de importhandleiding voor Apple Photos</a>.',
      howto: {
        name: 'Je foto\u2019s verhuizen van Google Photos naar Siegu',
        description: 'Een private, offline manier om Google Photos te verlaten: exporteer met Takeout, importeer in Siegu en verwerk alles op je eigen apparaat.',
        steps: [
          { name: 'Exporteer uit Google Photos', text: 'Ga naar takeout.google.com, deselecteer alle producten en kies daarna Google Photos om je bibliotheek te exporteren.' },
          { name: 'Download je archieven en pak ze uit', text: 'Google mailt je ZIP- of TGZ-archieven. Download ze en pak ze uit in een lokale map.' },
          { name: 'Installeer Siegu', text: 'Download Siegu voor Windows of Linux. Het is gratis en werkt volledig offline.' },
          { name: 'Importeer de uitgepakte map', text: 'Importeer in Siegu een bestaande bibliotheek en kies de uitgepakte Google Takeout-map (of losse mappen).' },
          { name: 'Laat AI op je apparaat de rest doen', text: 'Siegu ontdubbelt, organiseert en indexeert je foto\u2019s voor AI-zoeken, allemaal op je machine, er wordt niets geüpload.' },
        ],
      },
    },
    fr: {
      title: 'Importer de Google Photos vers Siegu, en privé, hors ligne, sur votre appareil',
      description: 'Guide étape par étape pour déplacer vos photos de Google Photos vers Siegu avec Google Takeout. Votre bibliothèque et l\u2019IA qui l\u2019organise restent sur votre appareil.',
      hero: {
        eyebrow: 'Guide',
        title: 'Importer de Google Photos vers Siegu',
        sub: 'Une façon privée et hors ligne de quitter Google Photos. Exportez avec Google Takeout, importez dans Siegu, et laissez l\u2019IA sur votre appareil organiser et indexer le tout sur votre propre machine. Rien n\u2019est mis en ligne.',
      },
      steps: [
        { h: '1. Exportez votre bibliothèque', paras: ['Allez sur <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, désélectionnez tous les produits, puis resélectionnez <strong>Google Photos</strong>. Choisissez une taille d\u2019archive adaptée à votre connexion, puis exportez.'] },
        { h: '2. Téléchargez et extrayez', paras: ['Google vous envoie une ou plusieurs archives (ZIP ou TGZ) par e-mail. Téléchargez-les toutes et extrayez-les dans un dossier sur la machine où Siegu est installé.'] },
        { h: '3. Installez Siegu', paras: ['Téléchargez l\u2019application gratuite Siegu pour Windows ou Linux. Elle fonctionne hors ligne et ne met jamais vos photos en ligne. Sur Mac ? Inscrivez-vous sur la liste d\u2019attente macOS et nous vous préviendrons dès son lancement.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Télécharger Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Essayer la démo en direct</a>'] },
        { h: '4. Importez le dossier extrait', paras: ['Dans Siegu, importez une bibliothèque existante et pointez vers le dossier Takeout extrait. Takeout conserve vos médias dans des dossiers comme <code>Photos from 2020</code> et un dossier <code>Albums</code>. Vous pouvez importer tout l\u2019extrait ou des dossiers individuels.'] },
        { h: '5. Laissez l\u2019IA sur votre appareil faire le reste', paras: ['Siegu déduplique, organise et indexe vos photos pour la recherche IA, le tout sur votre appareil, même hors ligne. Une fois que tout est là et vérifié, vous pouvez supprimer les originaux du cloud dans Google Photos.'] },
      ],
      note: {
        strong: 'Importé depuis iCloud ?',
        text: 'Le même flux d\u2019import fonctionne : téléchargez votre bibliothèque iCloud, puis importez le dossier dans Siegu. Le traitement reste local et privé.',
      },
      takeoutNote: { strong: "Attention : les dates Takeout peuvent être fausses.", text: "Google Takeout se trompe parfois de dates sur certaines photos. La date stockée par Google peut se trouver dans un fichier JSON séparé à côté de la photo au lieu d'être dedans, et certaines applications affichent alors le jour de l'export au lieu du jour de la prise de vue. C'est le fonctionnement de l'export Google, pas quelque chose que Siegu fait." },
      closing: 'Gardez vos souvenirs et laissez le cloud derrière vous. Voyez comment le <a href="docs.html#security-privacy">modèle de sécurité</a> de Siegu garde tout sur votre machine, ou lisez la <a href="compare.html">comparaison complète avec Google Photos</a>. Vous venez plutôt d\u2019Apple Photos sur Mac ? <a href="guide-apple-photos.html">Lisez le guide d\u2019import Apple Photos</a>.',
      howto: {
        name: 'Comment déplacer vos photos de Google Photos vers Siegu',
        description: 'Une façon privée et hors ligne de quitter Google Photos : exportez avec Takeout, importez dans Siegu et traitez le tout sur votre propre appareil.',
        steps: [
          { name: 'Exporter depuis Google Photos', text: 'Allez sur takeout.google.com, désélectionnez tous les produits, puis choisissez Google Photos pour exporter votre bibliothèque.' },
          { name: 'Télécharger et extraire vos archives', text: 'Google vous envoie des archives ZIP ou TGZ par e-mail. Téléchargez-les et extrayez-les dans un dossier local.' },
          { name: 'Installer Siegu', text: 'Téléchargez Siegu pour Windows ou Linux. C\u2019est gratuit et ça fonctionne entièrement hors ligne.' },
          { name: 'Importer le dossier extrait', text: 'Dans Siegu, importez une bibliothèque existante et choisissez le dossier Google Takeout extrait (ou des dossiers individuels).' },
          { name: 'Laisser l\u2019IA sur votre appareil faire le reste', text: 'Siegu déduplique, organise et indexe vos photos pour la recherche IA, le tout sur votre machine, rien n\u2019est mis en ligne.' },
        ],
      },
    },
    es: {
      title: 'Importar de Google Photos a Siegu, en privado, sin conexión y en tu dispositivo',
      description: 'Guía paso a paso para mover tus fotos de Google Photos a Siegu con Google Takeout. Tu biblioteca y la IA que la organiza se quedan en tu dispositivo.',
      hero: {
        eyebrow: 'Guía',
        title: 'Importar de Google Photos a Siegu',
        sub: 'Una forma privada y sin conexión de dejar Google Photos. Exporta con Google Takeout, importa en Siegu y deja que la IA en tu dispositivo organice e indexe todo en tu propia máquina. No se sube nada.',
      },
      steps: [
        { h: '1. Exporta tu biblioteca', paras: ['Ve a <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, desmarca todos los productos y vuelve a marcar <strong>Google Photos</strong>. Elige un tamaño de exportación adecuado para tu conexión y exporta.'] },
        { h: '2. Descarga y extrae', paras: ['Google te envía uno o más archivos (ZIP o TGZ) por correo. Descárgalos todos y extráelos en una carpeta de la máquina donde está Siegu.'] },
        { h: '3. Instala Siegu', paras: ['Descarga la aplicación gratuita de Siegu para Windows o Linux. Funciona sin conexión y nunca sube tus fotos. ¿Usas Mac? Únete a la lista de espera de macOS y te avisaremos cuando se lance.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Descargar Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Probar la demo en vivo</a>'] },
        { h: '4. Importa la carpeta extraída', paras: ['En Siegu, importa una biblioteca existente y apunta a la carpeta Takeout extraída. Takeout guarda tus medios en carpetas como <code>Photos from 2020</code> y una carpeta <code>Albums</code>. Puedes importar todo el contenido o carpetas individuales.'] },
        { h: '5. Deja que la IA en tu dispositivo haga el resto', paras: ['Siegu elimina duplicados, organiza e indexa tus fotos para la búsqueda con IA, todo en tu dispositivo, incluso sin conexión. Una vez que todo esté dentro y revisado, puedes borrar los originales de la nube en Google Photos.'] },
      ],
      note: {
        strong: '¿Importado desde iCloud?',
        text: 'El mismo flujo de importación funciona: descarga tu biblioteca de iCloud y luego importa la carpeta en Siegu. El procesamiento sigue siendo local y privado.',
      },
      takeoutNote: { strong: "Ojo: las fechas de Takeout pueden estar mal.", text: "Google Takeout a veces pone mal las fechas en algunas fotos. La fecha que guardó Google puede estar en un archivo JSON aparte junto a la foto en lugar de dentro de ella, y algunas aplicaciones muestran entonces el día que exportaste en lugar del día en que se tomó la foto. Así funciona la exportación de Google, no es algo que haga Siegu." },
      closing: 'Quédate con tus recuerdos y deja atrás la nube. Mira cómo el <a href="docs.html#security-privacy">modelo de seguridad</a> de Siegu mantiene todo en tu máquina, o lee la <a href="compare.html">comparación completa con Google Photos</a>. ¿Vienes de Apple Photos en un Mac? <a href="guide-apple-photos.html">Lee la guía de importación de Apple Photos</a>.',
      howto: {
        name: 'Cómo mover tus fotos de Google Photos a Siegu',
        description: 'Una forma privada y sin conexión de dejar Google Photos: exporta con Takeout, importa en Siegu y procesa todo en tu propio dispositivo.',
        steps: [
          { name: 'Exportar desde Google Photos', text: 'Ve a takeout.google.com, desmarca todos los productos y elige Google Photos para exportar tu biblioteca.' },
          { name: 'Descargar y extraer tus archivos', text: 'Google te envía archivos ZIP o TGZ por correo. Descárgalos y extráelos en una carpeta local.' },
          { name: 'Instalar Siegu', text: 'Descarga Siegu para Windows o Linux. Es gratis y funciona totalmente sin conexión.' },
          { name: 'Importar la carpeta extraída', text: 'En Siegu, importa una biblioteca existente y elige la carpeta Google Takeout extraída (o carpetas individuales).' },
          { name: 'Dejar que la IA en tu dispositivo haga el resto', text: 'Siegu elimina duplicados, organiza e indexa tus fotos para la búsqueda con IA, todo en tu máquina, no se sube nada.' },
        ],
      },
    },
    pap: {
      title: 'Importá for di Google Photos pa Siegu, privá, sin internet, riba bo aparato',
      description: 'Guia paso pa paso pa move bo fotonan for di Google Photos pa Siegu ku Google Takeout. Bo biblioteka i e IA ku ta organis\u2019é ta keda riba bo aparato.',
      hero: {
        eyebrow: 'Guia',
        title: 'Importá for di Google Photos pa Siegu',
        sub: 'Un manera privá i sin internet pa laga Google Photos. Eksportá ku Google Takeout, importá den Siegu, i laga IA riba bo aparato organisá i indeksá tur kos riba bo mesun mashin. Nada ta subi.',
      },
      steps: [
        { h: '1. Eksportá bo biblioteka', paras: ['Bai na <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, kita marka di tur produkto, despues marka <strong>Google Photos</strong> atrobe. Skohe un tamaño di archivo ku ta pas ku bo konekshon i eksportá.'] },
        { h: '2. Download i sak\u2019é', paras: ['Google ta manda bo un òf mas archivo (ZIP òf TGZ) via email. Download nan tur i sak\u2019é den un folder riba e mashin kaminda Siegu ta.'] },
        { h: '3. Instalá Siegu', paras: ['Tuma e aplikashon grátis di Siegu pa Windows òf Linux. E ta traha sin internet i nunka ta subi bo fotonan. Riba Mac? Inskribí bo mes riba e lista di espera di macOS i nos ta manda bo un email ora e ta kla.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Download Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Wak e demo bibu</a>'] },
        { h: '4. Importá e folder ku bo a saka', paras: ['Den Siegu, importá un biblioteka ku ya tin i apuntá na e folder Takeout ku bo a saka. Takeout ta warda bo media den folder manera <code>Photos from 2020</code> i un folder <code>Albums</code>. Bo por importá tur e kontenido òf foldernan separá.'] },
        { h: '5. Laga IA riba bo aparato hasi e resto', paras: ['Siegu ta kita duplikado, ta organisá i ta indeksá bo fotonan pa búskeda ku IA, tur riba bo aparato, asta sin internet. Ora tur kos ta aden i bo a kontròl\u2019é, bo por borra e originalnan for di nubia den Google Photos.'] },
      ],
      note: {
        strong: 'Importá for di iCloud?',
        text: 'E mesun forma di importá ta traha: download bo biblioteka di iCloud, despues importá e folder den Siegu. E prosesamentu ta keda lokal i privá.',
      },
      takeoutNote: { strong: "Atenshon: fechanan di Takeout por ta robes.", text: "Google Takeout tin biaha ta pone e fechanan robes riba algun potrèt. E fecha ku Google a warda por ta den un file JSON separá banda di e potrèt en bes di aden, p'esey algun app ta mustra e dia ku bo a eksportá en bes di e dia ku e potrèt a wòrdu saká. Asina e eksport di Google ta traha, no ta algu ku Siegu ta hasi." },
      closing: 'Tene bo rekuerdonan i laga e nubia tras. Wak kon e <a href="docs.html#security-privacy">modelo di seguridat</a> di Siegu ta tene tur kos riba bo mashin, òf lesa e <a href="compare.html">komparashon kompleto ku Google Photos</a>. Bo ta bini for di Apple Photos riba Mac? <a href="guide-apple-photos.html">Lesa e guia di importashon di Apple Photos</a>.',
      howto: {
        name: 'Kon pa move bo fotonan for di Google Photos pa Siegu',
        description: 'Un manera privá i sin internet pa laga Google Photos: eksportá ku Takeout, importá den Siegu i prosesá tur kos riba bo mesun aparato.',
        steps: [
          { name: 'Eksportá for di Google Photos', text: 'Bai na takeout.google.com, kita marka di tur produkto, despues skohe Google Photos pa eksportá bo biblioteka.' },
          { name: 'Download i saka bo archivonan', text: 'Google ta manda bo archivo ZIP òf TGZ via email. Download nan i sak\u2019é den un folder lokal.' },
          { name: 'Instalá Siegu', text: 'Download Siegu pa Windows òf Linux. Ta grátis i ta traha kompletamente sin internet.' },
          { name: 'Importá e folder ku bo a saka', text: 'Den Siegu, importá un biblioteka ku ya tin i skohe e folder Google Takeout ku bo a saka (òf foldernan separá).' },
          { name: 'Laga IA riba bo aparato hasi e resto', text: 'Siegu ta kita duplikado, ta organisá i ta indeksá bo fotonan pa búskeda ku IA, tur riba bo mashin, nada ta subi.' },
        ],
      },
    },
    de: {
      title: 'Von Google Photos zu Siegu importieren, privat, offline, auf deinem Gerät',
      description: 'Schritt-für-Schritt-Anleitung, um deine Fotos mit Google Takeout von Google Photos zu Siegu zu übertragen. Deine Bibliothek und die KI, die sie organisiert, bleiben auf deinem Gerät.',
      hero: {
        eyebrow: 'Anleitung',
        title: 'Von Google Photos zu Siegu importieren',
        sub: 'Ein privater Weg ohne Internet, um Google Photos zu verlassen. Exportiere mit Google Takeout, importiere in Siegu und lass die KI auf deinem Gerät alles auf deinem eigenen Rechner organisieren und indexieren. Es wird nichts hochgeladen.',
      },
      steps: [
        { h: '1. Bibliothek exportieren', paras: ['Geh zu <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, wähle alle Produkte ab und dann <strong>Google Photos</strong> wieder aus. Wähle eine Archivgröße, die zu deiner Verbindung passt, und exportiere.'] },
        { h: '2. Herunterladen und entpacken', paras: ['Google schickt dir ein oder mehrere Archive (ZIP oder TGZ) per E-Mail. Lade sie alle herunter und entpacke sie in einen Ordner auf dem Rechner, auf dem Siegu läuft.'] },
        { h: '3. Siegu installieren', paras: ['Hol dir die kostenlose Siegu-App für Windows oder Linux. Sie funktioniert offline und lädt deine Fotos nie hoch. Auf einem Mac? Trag dich in die macOS-Warteliste ein und wir mailen dir, sobald sie verfügbar ist.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Siegu herunterladen</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Live-Demo ausprobieren</a>'] },
        { h: '4. Den entpackten Ordner importieren', paras: ['Importiere in Siegu eine vorhandene Bibliothek und zeige auf den entpackten Takeout-Ordner. Takeout legt deine Medien in Ordnern wie <code>Photos from 2020</code> und einem Ordner <code>Albums</code> ab. Du kannst den gesamten Export oder einzelne Ordner importieren.'] },
        { h: '5. Die KI auf deinem Gerät den Rest machen lassen', paras: ['Siegu entfernt Duplikate, organisiert und indexiert deine Fotos für die KI-Suche, alles auf deinem Gerät, sogar offline. Wenn alles drin ist und du es geprüft hast, kannst du die Cloud-Originale in Google Photos löschen.'] },
      ],
      note: {
        strong: 'Aus iCloud importiert?',
        text: 'Derselbe Import funktioniert auch: Lade deine iCloud-Bibliothek herunter und importiere dann den Ordner in Siegu. Die Verarbeitung bleibt lokal und privat.',
      },
      takeoutNote: { strong: "Achtung: Takeout-Daten können falsch sein.", text: "Google Takeout setzt die Daten mancher Fotos manchmal falsch. Das Datum, das Google gespeichert hat, kann in einer separaten JSON-Datei neben dem Foto liegen statt darin, und manche Apps zeigen dann den Tag des Exports statt den Tag, an dem das Foto aufgenommen wurde. So funktioniert der Export von Google, nicht etwas, das Siegu macht." },
      closing: 'Behalte deine Erinnerungen und lass die Cloud hinter dir. Sieh, wie das <a href="docs.html#security-privacy">Sicherheitsmodell</a> von Siegu alles auf deinem Rechner hält, oder lies den <a href="compare.html">vollständigen Vergleich mit Google Photos</a>. Kommst du stattdessen von Apple Photos auf einem Mac? <a href="guide-apple-photos.html">Lies die Importanleitung für Apple Photos</a>.',
      howto: {
        name: 'Fotos von Google Photos zu Siegu übertragen',
        description: 'Ein privater Weg ohne Internet, um Google Photos zu verlassen: mit Takeout exportieren, in Siegu importieren und alles auf dem eigenen Gerät verarbeiten.',
        steps: [
          { name: 'Aus Google Photos exportieren', text: 'Geh zu takeout.google.com, wähle alle Produkte ab und dann Google Photos, um deine Bibliothek zu exportieren.' },
          { name: 'Archive herunterladen und entpacken', text: 'Google schickt dir ZIP- oder TGZ-Archive per E-Mail. Lade sie herunter und entpacke sie in einen lokalen Ordner.' },
          { name: 'Siegu installieren', text: 'Lade Siegu für Windows oder Linux herunter. Es ist kostenlos und funktioniert komplett offline.' },
          { name: 'Den entpackten Ordner importieren', text: 'Importiere in Siegu eine vorhandene Bibliothek und wähle den entpackten Google-Takeout-Ordner (oder einzelne Ordner).' },
          { name: 'Die KI auf deinem Gerät den Rest machen lassen', text: 'Siegu entfernt Duplikate, organisiert und indexiert deine Fotos für die KI-Suche, alles auf deinem Rechner, es wird nichts hochgeladen.' },
        ],
      },
    },
    it: {
      title: 'Importare da Google Photos a Siegu, in privato, offline, sul tuo dispositivo',
      description: 'Guida passo passo per spostare le tue foto da Google Photos a Siegu con Google Takeout. La tua libreria e l\u2019IA che la organizza restano sul tuo dispositivo.',
      hero: {
        eyebrow: 'Guida',
        title: 'Importare da Google Photos a Siegu',
        sub: 'Un modo privato e offline per lasciare Google Photos. Esporta con Google Takeout, importa in Siegu e lascia che l\u2019IA sul tuo dispositivo organizzi e indicizzi tutto sulla tua macchina. Non viene caricato nulla.',
      },
      steps: [
        { h: '1. Esporta la tua libreria', paras: ['Vai su <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, deseleziona tutti i prodotti e poi riseleziona <strong>Google Photos</strong>. Scegli una dimensione di archivio adatta alla tua connessione ed esporta.'] },
        { h: '2. Scarica ed estrai', paras: ['Google ti invia uno o più archivi (ZIP o TGZ) via e-mail. Scaricali tutti ed estraili in una cartella sul computer dove si trova Siegu.'] },
        { h: '3. Installa Siegu', paras: ['Scarica l\u2019app gratuita di Siegu per Windows o Linux. Funziona offline e non carica mai le tue foto. Su Mac? Iscriviti alla lista d\u2019attesa macOS e ti scriveremo appena sarà disponibile.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Scarica Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Prova la demo dal vivo</a>'] },
        { h: '4. Importa la cartella estratta', paras: ['In Siegu, importa una libreria esistente e punta alla cartella Takeout estratta. Takeout conserva i tuoi media in cartelle come <code>Photos from 2020</code> e una cartella <code>Albums</code>. Puoi importare l\u2019intero contenuto o singole cartelle.'] },
        { h: '5. Lascia che l\u2019IA sul tuo dispositivo faccia il resto', paras: ['Siegu deduplica, organizza e indicizza le tue foto per la ricerca IA, tutto sul tuo dispositivo, anche offline. Una volta che tutto è dentro e controllato, puoi eliminare gli originali dal cloud in Google Photos.'] },
      ],
      note: {
        strong: 'Importato da iCloud?',
        text: 'Lo stesso flusso di importazione funziona: scarica la tua libreria iCloud, poi importa la cartella in Siegu. L\u2019elaborazione resta locale e privata.',
      },
      takeoutNote: { strong: "Attenzione: le date di Takeout possono essere sbagliate.", text: "Google Takeout a volte sbaglia le date di alcune foto. La data salvata da Google può trovarsi in un file JSON separato accanto alla foto invece che al suo interno, e alcune app mostrano allora il giorno dell'esportazione invece del giorno in cui la foto è stata scattata. È così che funziona l'esportazione di Google, non è qualcosa che fa Siegu." },
      closing: 'Tieni i tuoi ricordi e lascia il cloud alle spalle. Vedi come il <a href="docs.html#security-privacy">modello di sicurezza</a> di Siegu tiene tutto sulla tua macchina, oppure leggi il <a href="compare.html">confronto completo con Google Photos</a>. Vieni invece da Apple Photos su Mac? <a href="guide-apple-photos.html">Leggi la guida all\u2019importazione da Apple Photos</a>.',
      howto: {
        name: 'Come spostare le tue foto da Google Photos a Siegu',
        description: 'Un modo privato e offline per lasciare Google Photos: esporta con Takeout, importa in Siegu ed elabora tutto sul tuo dispositivo.',
        steps: [
          { name: 'Esportare da Google Photos', text: 'Vai su takeout.google.com, deseleziona tutti i prodotti e poi scegli Google Photos per esportare la tua libreria.' },
          { name: 'Scaricare ed estrarre i tuoi archivi', text: 'Google ti invia archivi ZIP o TGZ via e-mail. Scaricali ed estraili in una cartella locale.' },
          { name: 'Installare Siegu', text: 'Scarica Siegu per Windows o Linux. È gratis e funziona completamente offline.' },
          { name: 'Importare la cartella estratta', text: 'In Siegu, importa una libreria esistente e scegli la cartella Google Takeout estratta (o singole cartelle).' },
          { name: 'Lasciare che l\u2019IA sul tuo dispositivo faccia il resto', text: 'Siegu deduplica, organizza e indicizza le tue foto per la ricerca IA, tutto sulla tua macchina, non viene caricato nulla.' },
        ],
      },
    },
    pt: {
      title: 'Importar do Google Photos para o Siegu, em privado, offline e no teu dispositivo',
      description: 'Guia passo a passo para moveres as tuas fotos do Google Photos para o Siegu com o Google Takeout. A tua biblioteca e a IA que a organiza ficam no teu dispositivo.',
      hero: {
        eyebrow: 'Guia',
        title: 'Importar do Google Photos para o Siegu',
        sub: 'Uma forma privada e offline de deixar o Google Photos. Exporta com o Google Takeout, importa no Siegu e deixa a IA no teu dispositivo organizar e indexar tudo na tua própria máquina. Nada é carregado.',
      },
      steps: [
        { h: '1. Exporta a tua biblioteca', paras: ['Vai a <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, desmarca todos os produtos e volta a marcar o <strong>Google Photos</strong>. Escolhe um tamanho de arquivo adequado à tua ligação e exporta.'] },
        { h: '2. Descarrega e extrai', paras: ['A Google envia-te um ou mais arquivos (ZIP ou TGZ) por e-mail. Descarrega-os todos e extrai-os para uma pasta na máquina onde está o Siegu.'] },
        { h: '3. Instala o Siegu', paras: ['Descarrega a aplicação gratuita do Siegu para Windows ou Linux. Funciona offline e nunca carrega as tuas fotos. Num Mac? Junta-te à lista de espera do macOS e avisamos-te por email quando estiver disponível.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Descarregar o Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Experimentar a demo ao vivo</a>'] },
        { h: '4. Importa a pasta extraída', paras: ['No Siegu, importa uma biblioteca existente e aponta para a pasta Takeout extraída. O Takeout guarda os teus média em pastas como <code>Photos from 2020</code> e uma pasta <code>Albums</code>. Podes importar todo o conteúdo ou pastas individuais.'] },
        { h: '5. Deixa a IA no teu dispositivo fazer o resto', paras: ['O Siegu remove duplicados, organiza e indexa as tuas fotos para a pesquisa com IA, tudo no teu dispositivo, mesmo offline. Quando estiver tudo dentro e verificado, podes apagar os originais da nuvem no Google Photos.'] },
      ],
      note: {
        strong: 'Importado do iCloud?',
        text: 'O mesmo fluxo de importação funciona: descarrega a tua biblioteca do iCloud e depois importa a pasta no Siegu. O processamento continua a ser local e privado.',
      },
      takeoutNote: { strong: "Atenção: as datas do Takeout podem estar erradas.", text: "O Google Takeout por vezes erra as datas de algumas fotos. A data guardada pela Google pode estar num ficheiro JSON separado ao lado da foto em vez de dentro dela, e algumas aplicações mostram então o dia em que exportaste em vez do dia em que a foto foi tirada. É assim que funciona a exportação da Google, não é algo que o Siegu faça." },
      closing: 'Fica com as tuas memórias e deixa a nuvem para trás. Vê como o <a href="docs.html#security-privacy">modelo de segurança</a> do Siegu mantém tudo na tua máquina, ou lê a <a href="compare.html">comparação completa com o Google Photos</a>. Vens do Apple Photos num Mac? <a href="guide-apple-photos.html">Lê o guia de importação do Apple Photos</a>.',
      howto: {
        name: 'Como moveres as tuas fotos do Google Photos para o Siegu',
        description: 'Uma forma privada e offline de deixar o Google Photos: exporta com o Takeout, importa no Siegu e processa tudo no teu próprio dispositivo.',
        steps: [
          { name: 'Exportar do Google Photos', text: 'Vai a takeout.google.com, desmarca todos os produtos e escolhe o Google Photos para exportar a tua biblioteca.' },
          { name: 'Descarregar e extrair os teus arquivos', text: 'A Google envia-te arquivos ZIP ou TGZ por e-mail. Descarrega-os e extrai-os para uma pasta local.' },
          { name: 'Instalar o Siegu', text: 'Descarrega o Siegu para Windows ou Linux. É grátis e funciona completamente offline.' },
          { name: 'Importar a pasta extraída', text: 'No Siegu, importa uma biblioteca existente e escolhe a pasta Google Takeout extraída (ou pastas individuais).' },
          { name: 'Deixar a IA no teu dispositivo fazer o resto', text: 'O Siegu remove duplicados, organiza e indexa as tuas fotos para a pesquisa com IA, tudo na tua máquina, nada é carregado.' },
        ],
      },
    },
  },
  'guide-apple-photos.html': {
    en: {
      title: 'Import from Apple Photos into Siegu',
      description: 'Step-by-step guide to move your photos from Apple Photos to Siegu. Export unmodified originals on your Mac, import the folder, and let on-device AI organize everything locally.',
      steps: [
        { h: '1. Get the originals onto your Mac first', paras: ['If you use iCloud Photos, check Photos &gt; Settings &gt; iCloud first. Pick <strong>Download Originals to this Mac</strong> and wait until the sync finishes. With <strong>Optimize Mac Storage</strong> on, some of your full size originals live only in iCloud, not on your Mac, and an export would miss them. For a large library this can take overnight, and you need enough free disk space to hold it.'] },
        { h: '2. Export unmodified originals', paras: ['Select the photos you want, or press Command-A for all of them. Then choose <strong>File &gt; Export &gt; Export Unmodified Original</strong>. This gives you the exact files as they were imported, with no edits applied. Tick <strong>Export IPTC as XMP</strong> if you added titles or keywords in Photos and want them saved as small sidecar files next to each photo. Under File Name, keep the file names; under Subfolder Format, pick None for one flat folder or Moment Name to split the export into folders. Click Export, choose a folder, then click Export Originals.', 'A Live Photo exports as two files, a still image and a short video, and Siegu imports both. Edits you made in Photos are not in the unmodified originals. If an edit matters to you, export those photos separately with File &gt; Export &gt; Export Photos and pick a format.'] },
        { h: '3. Install Siegu', paras: ['Siegu for Mac is coming soon. Join the macOS waitlist and we will email you the moment the Apple Silicon build is ready. Until then, you can try the live demo in your browser, no install needed.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">Join the macOS waitlist</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Try the live demo</a>'] },
        { h: '4. Import the exported folder', paras: ['In Siegu, import an existing library and point it at the folder you exported to. You can import the whole folder or individual subfolders. HEIC files import directly, and so do the video files that came with your Live Photos.'] },
        { h: '5. Let on-device AI do the rest', paras: ['Siegu deduplicates, organizes and indexes your photos for AI search, all on your device, even offline. Once it is in and double-checked, you can decide what to do with the library in Apple Photos.'] },
      ],
      note: {
        strong: 'Do not delete anything from iCloud yet.',
        text: 'Deleting a photo from iCloud Photos removes it everywhere, including your phone. Finish the export, check the files open in Siegu, and only then touch the library in Apple Photos.',
      },
      closing: 'Keep your memories, ditch the cloud. See how Siegu\'s <a href="docs.html#security-privacy">security model</a> keeps everything on your machine. Coming from Google Photos instead? <a href="guide-google-photos.html">Read the Google Photos import guide</a>.',
      howto: {
        name: 'How to move your photos from Apple Photos to Siegu',
        description: 'A private, offline way to leave Apple Photos: download originals to your Mac, export with Photos, import into Siegu, and process everything on your own device.',
        steps: [
          { name: 'Download originals to your Mac', text: 'In Photos, open Settings, iCloud, and pick Download Originals to this Mac so the full library is on your Mac before you export.' },
          { name: 'Export unmodified originals', text: 'Select your photos, choose File, Export, Export Unmodified Original, and save them to a folder.' },
          { name: 'Install Siegu', text: 'Join the macOS waitlist. We will email you the moment the Apple Silicon build is ready to download.' },
          { name: 'Import the exported folder', text: 'In Siegu, import an existing library and select the exported folder (or individual folders).' },
          { name: 'Let on-device AI do the rest', text: 'Siegu deduplicates, organizes and indexes your photos for AI search, all on your machine, nothing uploaded.' },
        ],
      },
    },
    nl: {
      title: 'Importeren van Apple Photos naar Siegu',
      description: 'Stapsgewijze handleiding om je foto\u2019s van Apple Photos naar Siegu te verhuizen. Exporteer onbewerkte originelen op je Mac, importeer de map en laat AI op je apparaat alles lokaal organiseren.',
      steps: [
        { h: '1. Haal eerst de originelen naar je Mac', paras: ['Als je iCloud Foto\u2019s gebruikt, controleer dan eerst Foto\u2019s &gt; Instellingen &gt; iCloud. Kies <strong>Download originelen naar deze Mac</strong> en wacht tot de synchronisatie klaar is. Met <strong>Optimaliseer Mac-opslag</strong> aan staan sommige van je originele bestanden alleen in iCloud, niet op je Mac, en zou een export ze missen. Voor een grote bibliotheek kan dit een nacht duren, en je hebt genoeg vrije schijfruimte nodig om alles te bewaren.'] },
        { h: '2. Exporteer onbewerkte originelen', paras: ['Selecteer de foto\u2019s die je wilt, of druk op Command-A voor ze allemaal. Kies daarna <strong>Archief &gt; Exporteer &gt; Exporteer onbewerkt origineel</strong>. Dit geeft je de exacte bestanden zoals ze zijn geïmporteerd, zonder bewerkingen. Vink <strong>Exporteer IPTC als XMP</strong> aan als je titels of trefwoorden in Foto\u2019s hebt toegevoegd en die als kleine sidecarbestanden naast elke foto wilt bewaren. Houd bij Bestandsnaam de bestandsnamen aan; kies bij Submapindeling Geen voor één platte map of Momentnaam om de export in mappen te splitsen. Klik op Exporteer, kies een map en klik daarna op Exporteer originelen.', 'Een Live Photo exporteert als twee bestanden, een stilstaand beeld en een korte video, en Siegu importeert ze allebei. Bewerkingen die je in Foto\u2019s hebt gemaakt zitten niet in de onbewerkte originelen. Als een bewerking belangrijk voor je is, exporteer die foto\u2019s dan apart met Archief &gt; Exporteer &gt; Exporteer foto\u2019s en kies een formaat.'] },
        { h: '3. Installeer Siegu', paras: ['Siegu voor Mac komt eraan. Schrijf je in voor de macOS-wachtlijst en we mailen je zodra de Apple Silicon-versie klaar is om te downloaden. Tot die tijd kun je de live demo in je browser proberen, zonder installatie.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">Schrijf je in voor de macOS-wachtlijst</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Probeer de live demo</a>'] },
        { h: '4. Importeer de geëxporteerde map', paras: ['Importeer in Siegu een bestaande bibliotheek en wijs naar de map die je hebt geëxporteerd. Je kunt de hele map importeren of losse submappen. HEIC-bestanden importeren direct, net als de videobestanden die bij je Live Photos hoorden.'] },
        { h: '5. Laat AI op je apparaat de rest doen', paras: ['Siegu ontdubbelt, organiseert en indexeert je foto\u2019s voor AI-zoeken, allemaal op je eigen apparaat, zelfs offline. Zodra alles erin zit en dubbel gecontroleerd is, kun je beslissen wat je met de bibliotheek in Apple Photos doet.'] },
      ],
      note: {
        strong: 'Verwijder nog niets uit iCloud.',
        text: 'Een foto uit iCloud Foto\u2019s verwijderen verwijdert hem overal, ook op je telefoon. Rond de export af, controleer dat de bestanden in Siegu openen, en raak de bibliotheek in Apple Photos pas daarna aan.',
      },
      closing: 'Bewaar je herinneringen en laat de cloud achter je. Zie hoe het <a href="docs.html#security-privacy">beveiligingsmodel</a> van Siegu alles op je machine houdt. Kom je liever van Google Photos? <a href="guide-google-photos.html">Lees de importhandleiding voor Google Photos</a>.',
      howto: {
        name: 'Je foto\u2019s verhuizen van Apple Photos naar Siegu',
        description: 'Een private, offline manier om Apple Photos te verlaten: download originelen naar je Mac, exporteer met Foto\u2019s, importeer in Siegu en verwerk alles op je eigen apparaat.',
        steps: [
          { name: 'Download originelen naar je Mac', text: 'Open in Foto\u2019s Instellingen, iCloud, en kies Download originelen naar deze Mac zodat de volledige bibliotheek op je Mac staat voordat je exporteert.' },
          { name: 'Exporteer onbewerkte originelen', text: 'Selecteer je foto\u2019s, kies Archief, Exporteer, Exporteer onbewerkt origineel, en bewaar ze in een map.' },
          { name: 'Installeer Siegu', text: 'Schrijf je in voor de macOS-wachtlijst. We mailen je zodra de Apple Silicon-versie klaar is om te downloaden.' },
          { name: 'Importeer de geëxporteerde map', text: 'Importeer in Siegu een bestaande bibliotheek en kies de geëxporteerde map (of losse submappen).' },
          { name: 'Laat AI op je apparaat de rest doen', text: 'Siegu ontdubbelt, organiseert en indexeert je foto\u2019s voor AI-zoeken, allemaal op je machine, er wordt niets geüpload.' },
        ],
      },
    },
    fr: {
      title: 'Importer d\u2019Apple Photos vers Siegu',
      description: 'Guide étape par étape pour déplacer vos photos d\u2019Apple Photos vers Siegu. Exportez les originaux non modifiés sur votre Mac, importez le dossier, et laissez l\u2019IA sur votre appareil tout organiser en local.',
      steps: [
        { h: '1. Récupérez d\u2019abord les originaux sur votre Mac', paras: ['Si vous utilisez Photos iCloud, vérifiez d\u2019abord Photos &gt; Réglages &gt; iCloud. Choisissez <strong>Télécharger les originaux sur ce Mac</strong> et attendez la fin de la synchronisation. Avec <strong>Optimiser le stockage Mac</strong> activé, certains de vos originaux en pleine taille ne vivent que dans iCloud, pas sur votre Mac, et un export les raterait. Pour une grande bibliothèque, cela peut prendre toute une nuit, et il vous faut assez d\u2019espace disque libre pour tout contenir.'] },
        { h: '2. Exportez les originaux non modifiés', paras: ['Sélectionnez les photos que vous voulez, ou appuyez sur Commande-A pour toutes les prendre. Choisissez ensuite <strong>Fichier &gt; Exporter &gt; Exporter l\u2019original non modifié</strong>. Cela vous donne les fichiers exacts tels qu\u2019ils ont été importés, sans aucune retouche. Cochez <strong>Exporter les IPTC en XMP</strong> si vous avez ajouté des titres ou des mots-clés dans Photos et que vous voulez les enregistrer en petits fichiers sidecar à côté de chaque photo. Sous Nom de fichier, gardez les noms de fichiers ; sous Format du sous-dossier, choisissez Aucun pour un seul dossier plat ou Nom du moment pour diviser l\u2019export en dossiers. Cliquez sur Exporter, choisissez un dossier, puis cliquez sur Exporter les originaux.', 'Une Live Photo s\u2019exporte en deux fichiers, une image fixe et une courte vidéo, et Siegu importe les deux. Les retouches faites dans Photos ne sont pas dans les originaux non modifiés. Si une retouche compte pour vous, exportez ces photos séparément avec Fichier &gt; Exporter &gt; Exporter les photos et choisissez un format.'] },
        { h: '3. Installez Siegu', paras: ['Siegu pour Mac arrive bientôt. Inscrivez-vous sur la liste d\u2019attente macOS et nous vous préviendrons dès que la version Apple Silicon sera prête à télécharger. En attendant, vous pouvez essayer la démo en direct dans votre navigateur, sans rien installer.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">Inscrivez-vous sur la liste d’attente macOS</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Essayer la démo en direct</a>'] },
        { h: '4. Importez le dossier exporté', paras: ['Dans Siegu, importez une bibliothèque existante et pointez vers le dossier que vous avez exporté. Vous pouvez importer tout le dossier ou des sous-dossiers individuels. Les fichiers HEIC s\u2019importent directement, tout comme les fichiers vidéo venus avec vos Live Photos.'] },
        { h: '5. Laissez l\u2019IA sur votre appareil faire le reste', paras: ['Siegu déduplique, organise et indexe vos photos pour la recherche IA, le tout sur votre appareil, même hors ligne. Une fois que tout est là et vérifié, vous pouvez décider quoi faire de la bibliothèque dans Apple Photos.'] },
      ],
      note: {
        strong: 'Ne supprimez rien d\u2019iCloud pour l\u2019instant.',
        text: 'Supprimer une photo de Photos iCloud la supprime partout, y compris sur votre téléphone. Terminez l\u2019export, vérifiez que les fichiers s\u2019ouvrent dans Siegu, et ne touchez à la bibliothèque dans Apple Photos qu\u2019après.',
      },
      closing: 'Gardez vos souvenirs et laissez le cloud derrière vous. Voyez comment le <a href="docs.html#security-privacy">modèle de sécurité</a> de Siegu garde tout sur votre machine. Vous venez plutôt de Google Photos ? <a href="guide-google-photos.html">Lisez le guide d\u2019import Google Photos</a>.',
      howto: {
        name: 'Comment déplacer vos photos d\u2019Apple Photos vers Siegu',
        description: 'Une façon privée et hors ligne de quitter Apple Photos : téléchargez les originaux sur votre Mac, exportez avec Photos, importez dans Siegu et traitez le tout sur votre propre appareil.',
        steps: [
          { name: 'Télécharger les originaux sur votre Mac', text: 'Dans Photos, ouvrez Réglages, iCloud, et choisissez Télécharger les originaux sur ce Mac pour que toute la bibliothèque soit sur votre Mac avant d\u2019exporter.' },
          { name: 'Exporter les originaux non modifiés', text: 'Sélectionnez vos photos, choisissez Fichier, Exporter, Exporter l\u2019original non modifié, et enregistrez-les dans un dossier.' },
          { name: 'Installer Siegu', text: 'Inscrivez-vous sur la liste d\u2019attente macOS. Nous vous préviendrons dès que la version Apple Silicon sera prête à télécharger.' },
          { name: 'Importer le dossier exporté', text: 'Dans Siegu, importez une bibliothèque existante et choisissez le dossier exporté (ou des sous-dossiers individuels).' },
          { name: 'Laisser l\u2019IA sur votre appareil faire le reste', text: 'Siegu déduplique, organise et indexe vos photos pour la recherche IA, le tout sur votre machine, rien n\u2019est mis en ligne.' },
        ],
      },
    },
    es: {
      title: 'Importar de Apple Photos a Siegu',
      description: 'Guía paso a paso para mover tus fotos de Apple Photos a Siegu. Exporta los originales sin modificar en tu Mac, importa la carpeta y deja que la IA en tu dispositivo lo organice todo en local.',
      steps: [
        { h: '1. Primero descarga los originales en tu Mac', paras: ['Si usas Fotos en iCloud, revisa primero Fotos &gt; Ajustes &gt; iCloud. Elige <strong>Descargar originales en este Mac</strong> y espera a que termine la sincronización. Con <strong>Optimizar almacenamiento del Mac</strong> activado, algunos de tus originales a tamaño completo solo viven en iCloud, no en tu Mac, y una exportación los pasaría por alto. Para una biblioteca grande esto puede llevar toda la noche, y necesitas suficiente espacio libre en disco para guardarla.'] },
        { h: '2. Exporta los originales sin modificar', paras: ['Selecciona las fotos que quieras, o pulsa Comando-A para todas. Después elige <strong>Archivo &gt; Exportar &gt; Exportar original sin modificar</strong>. Esto te da los archivos exactos tal como se importaron, sin ediciones aplicadas. Marca <strong>Exportar IPTC como XMP</strong> si añadiste títulos o palabras clave en Fotos y quieres guardarlos como pequeños archivos sidecar junto a cada foto. En Nombre de archivo, mantén los nombres de archivo; en Formato de subcarpeta, elige Ninguno para una sola carpeta plana o Nombre de momento para dividir la exportación en carpetas. Haz clic en Exportar, elige una carpeta y luego haz clic en Exportar originales.', 'Una Live Photo se exporta como dos archivos, una imagen fija y un vídeo corto, y Siegu importa ambos. Las ediciones que hiciste en Fotos no están en los originales sin modificar. Si una edición te importa, exporta esas fotos por separado con Archivo &gt; Exportar &gt; Exportar fotos y elige un formato.'] },
        { h: '3. Instala Siegu', paras: ['Siegu para Mac llegará pronto. Únete a la lista de espera de macOS y te avisaremos cuando la versión para Apple Silicon esté lista para descargar. Mientras tanto, puedes probar la demo en vivo en tu navegador, sin instalar nada.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">Unirme a la lista de espera de macOS</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Probar la demo en vivo</a>'] },
        { h: '4. Importa la carpeta exportada', paras: ['En Siegu, importa una biblioteca existente y apunta a la carpeta que exportaste. Puedes importar toda la carpeta o subcarpetas individuales. Los archivos HEIC se importan directamente, y también los archivos de vídeo que venían con tus Live Photos.'] },
        { h: '5. Deja que la IA en tu dispositivo haga el resto', paras: ['Siegu elimina duplicados, organiza e indexa tus fotos para la búsqueda con IA, todo en tu dispositivo, incluso sin conexión. Una vez que todo esté dentro y revisado, puedes decidir qué hacer con la biblioteca en Apple Photos.'] },
      ],
      note: {
        strong: 'No borres nada de iCloud todavía.',
        text: 'Borrar una foto de Fotos en iCloud la borra en todas partes, incluido tu teléfono. Termina la exportación, comprueba que los archivos se abren en Siegu, y solo entonces toca la biblioteca en Apple Photos.',
      },
      closing: 'Quédate con tus recuerdos y deja atrás la nube. Mira cómo el <a href="docs.html#security-privacy">modelo de seguridad</a> de Siegu mantiene todo en tu máquina. ¿Vienes de Google Photos? <a href="guide-google-photos.html">Lee la guía de importación de Google Photos</a>.',
      howto: {
        name: 'Cómo mover tus fotos de Apple Photos a Siegu',
        description: 'Una forma privada y sin conexión de dejar Apple Photos: descarga los originales en tu Mac, exporta con Fotos, importa en Siegu y procesa todo en tu propio dispositivo.',
        steps: [
          { name: 'Descargar los originales en tu Mac', text: 'En Fotos, abre Ajustes, iCloud, y elige Descargar originales en este Mac para que toda la biblioteca esté en tu Mac antes de exportar.' },
          { name: 'Exportar los originales sin modificar', text: 'Selecciona tus fotos, elige Archivo, Exportar, Exportar original sin modificar, y guárdalas en una carpeta.' },
          { name: 'Instalar Siegu', text: 'Únete a la lista de espera de macOS. Te avisaremos cuando la versión para Apple Silicon esté lista para descargar.' },
          { name: 'Importar la carpeta exportada', text: 'En Siegu, importa una biblioteca existente y elige la carpeta exportada (o subcarpetas individuales).' },
          { name: 'Dejar que la IA en tu dispositivo haga el resto', text: 'Siegu elimina duplicados, organiza e indexa tus fotos para la búsqueda con IA, todo en tu máquina, no se sube nada.' },
        ],
      },
    },
    pap: {
      title: 'Importá for di Apple Photos pa Siegu',
      description: 'Guia paso pa paso pa move bo fotonan for di Apple Photos pa Siegu. Eksportá e originalnan sin modifikashon riba bo Mac, importá e folder, i laga IA riba bo aparato organisá tur kos lokal.',
      steps: [
        { h: '1. Tuma e originalnan riba bo Mac promé', paras: ['Si bo ta usa iCloud Photos, kontrolá Photos &gt; Settings &gt; iCloud promé. Skohe <strong>Download Originals to this Mac</strong> i warda te ora e sinkronisashon kaba. Ku <strong>Optimize Mac Storage</strong> sendí, algun di bo originalnan kompletu ta biba solamente den iCloud, no riba bo Mac, i un eksportashon lo pèrdè nan. Pa un biblioteka grandi esaki por tuma un anochi kompleto, i bo mester tin sufisiente espasio liber riba disk pa want\u2019é.'] },
        { h: '2. Eksportá e originalnan sin modifikashon', paras: ['Skohe e fotonan ku bo ke, òf primi Command-A pa tur nan. Despues skohe <strong>File &gt; Export &gt; Export Unmodified Original</strong>. Esaki ta duna bo e failnan eksakto manera nan a keda importá, sin ningun edishon apliká. Marka <strong>Export IPTC as XMP</strong> si bo a agregá titulo òf palabra klave den Photos i bo ke ward\u2019é komo failnan sidecar chikitu banda di kada foto. Bou di File Name, tene e nòmbernan di fail; bou di Subfolder Format, skohe None pa un folder plat so òf Moment Name pa parti e eksportashon den folder. Klik Export, skohe un folder, despues klik Export Originals.', 'Un Live Photo ta eksportá komo dos fail, un imágen stil i un video kòrtiku, i Siegu ta importá tur dos. E edishonnan ku bo a hasi den Photos no ta den e originalnan sin modifikashon. Si un edishon ta importante pa bo, eksportá e fotonan ei separá ku File &gt; Export &gt; Export Photos i skohe un formato.'] },
        { h: '3. Instalá Siegu', paras: ['Siegu pa Mac ta yegando pronto. Inskribí bo mes riba e lista di espera di macOS i nos ta manda bo un email ora e vershon pa Apple Silicon ta kla pa download. Mientras tanto, bo por purba e demo bibu den bo browser, sin instalá nada.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">Inskribí mi riba e lista di espera di macOS</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Wak e demo bibu</a>'] },
        { h: '4. Importá e folder ku bo a eksportá', paras: ['Den Siegu, importá un biblioteka ku ya tin i apuntá na e folder ku bo a eksportá. Bo por importá e folder kompleto òf subfoldernan separá. Failnan HEIC ta importá direktamente, i tambe e failnan di video ku a bini ku bo Live Photos.'] },
        { h: '5. Laga IA riba bo aparato hasi e resto', paras: ['Siegu ta kita duplikado, ta organisá i ta indeksá bo fotonan pa búskeda ku IA, tur riba bo aparato, asta sin internet. Ora tur kos ta aden i bo a kontròl\u2019é, bo por disidí kiko bo ta hasi ku e biblioteka den Apple Photos.'] },
      ],
      note: {
        strong: 'No borra nada for di iCloud ainda.',
        text: 'Bora un foto for di iCloud Photos ta bor\u2019é tur kaminda, inkluso riba bo telefòn. Kaba e eksportashon, kontrolá ku e failnan ta habri den Siegu, i solamente despues mishi ku e biblioteka den Apple Photos.',
      },
      closing: 'Tene bo rekuerdonan i laga e nubia tras. Wak kon e <a href="docs.html#security-privacy">modelo di seguridat</a> di Siegu ta tene tur kos riba bo mashin. Bo ta bini for di Google Photos? <a href="guide-google-photos.html">Lesa e guia di importashon di Google Photos</a>.',
      howto: {
        name: 'Kon pa move bo fotonan for di Apple Photos pa Siegu',
        description: 'Un manera privá i sin internet pa laga Apple Photos: download e originalnan riba bo Mac, eksportá ku Photos, importá den Siegu i prosesá tur kos riba bo mesun aparato.',
        steps: [
          { name: 'Download e originalnan riba bo Mac', text: 'Den Photos, habri Settings, iCloud, i skohe Download Originals to this Mac pa e biblioteka kompleto ta riba bo Mac promé ku bo eksportá.' },
          { name: 'Eksportá e originalnan sin modifikashon', text: 'Skohe bo fotonan, skohe File, Export, Export Unmodified Original, i ward\u2019é den un folder.' },
          { name: 'Instalá Siegu', text: 'Inskribí bo mes riba e lista di espera di macOS. Nos ta manda bo un email ora e vershon pa Apple Silicon ta kla pa download.' },
          { name: 'Importá e folder ku bo a eksportá', text: 'Den Siegu, importá un biblioteka ku ya tin i skohe e folder ku bo a eksportá (òf subfoldernan separá).' },
          { name: 'Laga IA riba bo aparato hasi e resto', text: 'Siegu ta kita duplikado, ta organisá i ta indeksá bo fotonan pa búskeda ku IA, tur riba bo mashin, nada ta subi.' },
        ],
      },
    },
    de: {
      title: 'Von Apple Photos zu Siegu importieren',
      description: 'Schritt-für-Schritt-Anleitung, um deine Fotos von Apple Photos zu Siegu zu übertragen. Exportiere unbearbeitete Originale auf deinem Mac, importiere den Ordner und lass die KI auf deinem Gerät alles lokal organisieren.',
      steps: [
        { h: '1. Erst die Originale auf deinen Mac holen', paras: ['Wenn du iCloud-Fotos nutzt, prüfe zuerst Fotos &gt; Einstellungen &gt; iCloud. Wähle <strong>Originale auf diesen Mac laden</strong> und warte, bis die Synchronisierung fertig ist. Bei aktiviertem <strong>Mac-Speicher optimieren</strong> liegen manche deiner Originale in voller Größe nur in iCloud, nicht auf deinem Mac, und ein Export würde sie verpassen. Bei einer großen Bibliothek kann das über Nacht dauern, und du brauchst genug freien Speicherplatz, um sie aufzunehmen.'] },
        { h: '2. Unbearbeitete Originale exportieren', paras: ['Wähle die Fotos aus, die du willst, oder drücke Befehl-A für alle. Wähle dann <strong>Ablage &gt; Exportieren &gt; Unbearbeitetes Original exportieren</strong>. Das gibt dir die genauen Dateien, wie sie importiert wurden, ohne angewendete Bearbeitungen. Setze einen Haken bei <strong>IPTC als XMP exportieren</strong>, wenn du in Fotos Titel oder Stichwörter hinzugefügt hast und sie als kleine Sidecar-Dateien neben jedem Foto speichern willst. Unter Dateiname behalte die Dateinamen; unter Unterordnerformat wähle Keine für einen flachen Ordner oder Momentname, um den Export in Ordner aufzuteilen. Klicke auf Exportieren, wähle einen Ordner und klicke dann auf Originale exportieren.', 'Ein Live Photo wird als zwei Dateien exportiert, ein Standbild und ein kurzes Video, und Siegu importiert beide. Bearbeitungen, die du in Fotos gemacht hast, sind in den unbearbeiteten Originalen nicht enthalten. Wenn dir eine Bearbeitung wichtig ist, exportiere diese Fotos separat mit Ablage &gt; Exportieren &gt; Fotos exportieren und wähle ein Format.'] },
        { h: '3. Siegu installieren', paras: ['Siegu für Mac kommt bald. Trag dich in die macOS-Warteliste ein und wir mailen dir, sobald die Apple Silicon-Version zum Download bereit ist. Bis dahin kannst du die Live-Demo in deinem Browser ausprobieren, ganz ohne Installation.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">In die macOS-Warteliste eintragen</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Live-Demo ausprobieren</a>'] },
        { h: '4. Den exportierten Ordner importieren', paras: ['Importiere in Siegu eine vorhandene Bibliothek und zeige auf den Ordner, den du exportiert hast. Du kannst den ganzen Ordner oder einzelne Unterordner importieren. HEIC-Dateien werden direkt importiert, ebenso die Videodateien, die mit deinen Live Photos kamen.'] },
        { h: '5. Die KI auf deinem Gerät den Rest machen lassen', paras: ['Siegu entfernt Duplikate, organisiert und indexiert deine Fotos für die KI-Suche, alles auf deinem Gerät, sogar offline. Wenn alles drin ist und du es geprüft hast, kannst du entscheiden, was du mit der Bibliothek in Apple Photos machst.'] },
      ],
      note: {
        strong: 'Lösche noch nichts aus iCloud.',
        text: 'Ein Foto aus iCloud-Fotos zu löschen, entfernt es überall, auch auf deinem Telefon. Schließe den Export ab, prüfe, ob die Dateien in Siegu öffnen, und fasse die Bibliothek in Apple Photos erst danach an.',
      },
      closing: 'Behalte deine Erinnerungen und lass die Cloud hinter dir. Sieh, wie das <a href="docs.html#security-privacy">Sicherheitsmodell</a> von Siegu alles auf deinem Rechner hält. Kommst du stattdessen von Google Photos? <a href="guide-google-photos.html">Lies die Importanleitung für Google Photos</a>.',
      howto: {
        name: 'Fotos von Apple Photos zu Siegu übertragen',
        description: 'Ein privater Weg ohne Internet, um Apple Photos zu verlassen: Originale auf deinen Mac laden, mit Fotos exportieren, in Siegu importieren und alles auf dem eigenen Gerät verarbeiten.',
        steps: [
          { name: 'Originale auf deinen Mac laden', text: 'Öffne in Fotos Einstellungen, iCloud, und wähle Originale auf diesen Mac laden, damit die gesamte Bibliothek vor dem Export auf deinem Mac liegt.' },
          { name: 'Unbearbeitete Originale exportieren', text: 'Wähle deine Fotos, wähle Ablage, Exportieren, Unbearbeitetes Original exportieren, und speichere sie in einem Ordner.' },
          { name: 'Siegu installieren', text: 'Trag dich in die macOS-Warteliste ein. Wir mailen dir, sobald die Apple Silicon-Version zum Download bereit ist.' },
          { name: 'Den exportierten Ordner importieren', text: 'Importiere in Siegu eine vorhandene Bibliothek und wähle den exportierten Ordner (oder einzelne Unterordner).' },
          { name: 'Die KI auf deinem Gerät den Rest machen lassen', text: 'Siegu entfernt Duplikate, organisiert und indexiert deine Fotos für die KI-Suche, alles auf deinem Rechner, es wird nichts hochgeladen.' },
        ],
      },
    },
    it: {
      title: 'Importare da Apple Photos a Siegu',
      description: 'Guida passo passo per spostare le tue foto da Apple Photos a Siegu. Esporta gli originali non modificati sul tuo Mac, importa la cartella e lascia che l\u2019IA sul tuo dispositivo organizzi tutto in locale.',
      steps: [
        { h: '1. Prima porta gli originali sul tuo Mac', paras: ['Se usi Foto di iCloud, controlla prima Foto &gt; Impostazioni &gt; iCloud. Scegli <strong>Scarica originali su questo Mac</strong> e attendi il completamento della sincronizzazione. Con <strong>Ottimizza spazio Mac</strong> attivo, alcuni dei tuoi originali a grandezza intera vivono solo su iCloud, non sul tuo Mac, e un\u2019esportazione li perderebbe. Per una libreria grande può volerci tutta la notte, e ti serve abbastanza spazio libero su disco per contenerla.'] },
        { h: '2. Esporta gli originali non modificati', paras: ['Seleziona le foto che vuoi, oppure premi Comando-A per prenderle tutte. Poi scegli <strong>File &gt; Esporta &gt; Esporta originale non modificato</strong>. Questo ti dà i file esatti come sono stati importati, senza modifiche applicate. Spunta <strong>Esporta IPTC come XMP</strong> se hai aggiunto titoli o parole chiave in Foto e vuoi salvarli come piccoli file sidecar accanto a ogni foto. Sotto Nome file, mantieni i nomi dei file; sotto Formato sottocartella, scegli Nessuno per una singola cartella piatta o Nome momento per dividere l\u2019esportazione in cartelle. Fai clic su Esporta, scegli una cartella, poi fai clic su Esporta originali.', 'Una Live Photo viene esportata come due file, un\u2019immagine fissa e un breve video, e Siegu importa entrambi. Le modifiche fatte in Foto non sono negli originali non modificati. Se una modifica ti sta a cuore, esporta quelle foto separatamente con File &gt; Esporta &gt; Esporta foto e scegli un formato.'] },
        { h: '3. Installa Siegu', paras: ['Siegu per Mac sta arrivando. Iscriviti alla lista d\u2019attesa macOS e ti scriveremo appena la versione Apple Silicon sarà pronta da scaricare. Nel frattempo puoi provare la demo dal vivo nel browser, senza installare nulla.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">Iscriviti alla lista d’attesa macOS</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Prova la demo dal vivo</a>'] },
        { h: '4. Importa la cartella esportata', paras: ['In Siegu, importa una libreria esistente e punta alla cartella che hai esportato. Puoi importare l\u2019intera cartella o singole sottocartelle. I file HEIC si importano direttamente, così come i file video arrivati con le tue Live Photo.'] },
        { h: '5. Lascia che l\u2019IA sul tuo dispositivo faccia il resto', paras: ['Siegu deduplica, organizza e indicizza le tue foto per la ricerca IA, tutto sul tuo dispositivo, anche offline. Una volta che tutto è dentro e controllato, puoi decidere cosa fare della libreria in Apple Photos.'] },
      ],
      note: {
        strong: 'Non eliminare ancora nulla da iCloud.',
        text: 'Eliminare una foto da Foto di iCloud la rimuove ovunque, incluso il tuo telefono. Finisci l\u2019esportazione, controlla che i file si aprano in Siegu, e tocca la libreria in Apple Photos solo dopo.',
      },
      closing: 'Tieni i tuoi ricordi e lascia il cloud alle spalle. Vedi come il <a href="docs.html#security-privacy">modello di sicurezza</a> di Siegu tiene tutto sulla tua macchina. Vieni invece da Google Photos? <a href="guide-google-photos.html">Leggi la guida all\u2019importazione da Google Photos</a>.',
      howto: {
        name: 'Come spostare le tue foto da Apple Photos a Siegu',
        description: 'Un modo privato e offline per lasciare Apple Photos: scarica gli originali sul tuo Mac, esporta con Foto, importa in Siegu ed elabora tutto sul tuo dispositivo.',
        steps: [
          { name: 'Scaricare gli originali sul tuo Mac', text: 'In Foto, apri Impostazioni, iCloud, e scegli Scarica originali su questo Mac così l\u2019intera libreria è sul tuo Mac prima di esportare.' },
          { name: 'Esportare gli originali non modificati', text: 'Seleziona le tue foto, scegli File, Esporta, Esporta originale non modificato, e salvale in una cartella.' },
          { name: 'Installare Siegu', text: 'Iscriviti alla lista d\u2019attesa macOS. Ti scriveremo appena la versione Apple Silicon sarà pronta da scaricare.' },
          { name: 'Importare la cartella esportata', text: 'In Siegu, importa una libreria esistente e scegli la cartella esportata (o singole sottocartelle).' },
          { name: 'Lasciare che l\u2019IA sul tuo dispositivo faccia il resto', text: 'Siegu deduplica, organizza e indicizza le tue foto per la ricerca IA, tutto sulla tua macchina, non viene caricato nulla.' },
        ],
      },
    },
    pt: {
      title: 'Importar do Apple Photos para o Siegu',
      description: 'Guia passo a passo para moveres as tuas fotos do Apple Photos para o Siegu. Exporta os originais sem modificações no teu Mac, importa a pasta e deixa a IA no teu dispositivo organizar tudo localmente.',
      steps: [
        { h: '1. Primeiro passa os originais para o teu Mac', paras: ['Se usas o iCloud Photos, verifica primeiro Fotografias &gt; Definições &gt; iCloud. Escolhe <strong>Descarregar originais para este Mac</strong> e espera que a sincronização termine. Com o <strong>Otimizar armazenamento do Mac</strong> ligado, alguns dos teus originais em tamanho completo só vivem no iCloud, não no teu Mac, e uma exportação iria perdê-los. Para uma biblioteca grande, isto pode levar a noite toda, e precisas de espaço livre suficiente em disco para a guardar.'] },
        { h: '2. Exporta os originais sem modificações', paras: ['Seleciona as fotos que queres, ou prime Comando-A para todas. Depois escolhe <strong>Ficheiro &gt; Exportar &gt; Exportar original sem modificações</strong>. Isto dá-te os ficheiros exatos tal como foram importados, sem edições aplicadas. Marca <strong>Exportar IPTC como XMP</strong> se adicionaste títulos ou palavras-chave em Fotografias e queres guardá-los como pequenos ficheiros sidecar junto a cada foto. Em Nome de ficheiro, mantém os nomes dos ficheiros; em Formato de subpasta, escolhe Nenhum para uma só pasta plana ou Nome de momento para dividir a exportação em pastas. Clica em Exportar, escolhe uma pasta e depois clica em Exportar originais.', 'Uma Live Photo exporta-se como dois ficheiros, uma imagem fixa e um vídeo curto, e o Siegu importa ambos. As edições que fizeste em Fotografias não estão nos originais sem modificações. Se uma edição é importante para ti, exporta essas fotos separadamente com Ficheiro &gt; Exportar &gt; Exportar fotografias e escolhe um formato.'] },
        { h: '3. Instala o Siegu', paras: ['Siegu para Mac está a caminho. Junta-te à lista de espera do macOS e avisamos-te por email quando a versão para Apple Silicon estiver pronta para descarregar. Entretanto, podes experimentar a demo ao vivo no teu navegador, sem instalar nada.', '<a class="btn btn-ink" href="#" data-action="open-waitlist" data-waitlist-source="macos">Juntar-me à lista de espera do macOS</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Experimentar a demo ao vivo</a>'] },
        { h: '4. Importa a pasta exportada', paras: ['No Siegu, importa uma biblioteca existente e aponta para a pasta que exportaste. Podes importar toda a pasta ou subpastas individuais. Os ficheiros HEIC importam-se diretamente, tal como os ficheiros de vídeo que vieram com as tuas Live Photos.'] },
        { h: '5. Deixa a IA no teu dispositivo fazer o resto', paras: ['O Siegu remove duplicados, organiza e indexa as tuas fotos para a pesquisa com IA, tudo no teu dispositivo, mesmo offline. Quando estiver tudo dentro e verificado, podes decidir o que fazer com a biblioteca no Apple Photos.'] },
      ],
      note: {
        strong: 'Ainda não apagues nada do iCloud.',
        text: 'Apagar uma foto do iCloud Photos remove-a em todo o lado, incluindo o teu telefone. Termina a exportação, verifica que os ficheiros abrem no Siegu, e só depois mexe na biblioteca no Apple Photos.',
      },
      closing: 'Fica com as tuas memórias e deixa a nuvem para trás. Vê como o <a href="docs.html#security-privacy">modelo de segurança</a> do Siegu mantém tudo na tua máquina. Vens do Google Photos? <a href="guide-google-photos.html">Lê o guia de importação do Google Photos</a>.',
      howto: {
        name: 'Como moveres as tuas fotos do Apple Photos para o Siegu',
        description: 'Uma forma privada e offline de deixar o Apple Photos: descarrega os originais para o teu Mac, exporta com Fotografias, importa no Siegu e processa tudo no teu próprio dispositivo.',
        steps: [
          { name: 'Descarregar os originais para o teu Mac', text: 'Em Fotografias, abre Definições, iCloud, e escolhe Descarregar originais para este Mac para que a biblioteca completa esteja no teu Mac antes de exportares.' },
          { name: 'Exportar os originais sem modificações', text: 'Seleciona as tuas fotos, escolhe Ficheiro, Exportar, Exportar original sem modificações, e guarda-as numa pasta.' },
          { name: 'Instalar o Siegu', text: 'Junta-te à lista de espera do macOS. Avisamos-te por email quando a versão para Apple Silicon estiver pronta para descarregar.' },
          { name: 'Importar a pasta exportada', text: 'No Siegu, importa uma biblioteca existente e escolhe a pasta exportada (ou subpastas individuais).' },
          { name: 'Deixar a IA no teu dispositivo fazer o resto', text: 'O Siegu remove duplicados, organiza e indexa as tuas fotos para a pesquisa com IA, tudo na tua máquina, nada é carregado.' },
        ],
      },
    },
  },
  'family.html': {
    en: {
      title: "Siegu for families: one plan, the whole household, no cloud",
      description: "Siegu Family is coming soon: one plan, up to 6 members, $23.99 a month, everything in Pro. Share your family library with no cloud account and no uploads. Join the waitlist for an early-bird discount.",
      introTitle: "Family photos should not live on a stranger's server",
      introParas: [
        "Share one library together, kids, grandparents, everyone, with no Google account, no uploads, and no stranger's server holding your family photos. Your photos stay on your devices.",
        "Family is one plan for the whole household. Everyone gets everything in Pro, the library stays in sync across every device, and members join by invitation. It is not ready yet. Join the waitlist and we will email you the moment it is, plus an early-bird discount.",
      ],
      benefitsTitle: "What Family gives you",
      benefits: [
        { strong: "Up to 6 members, one price.", text: "Mum, dad, kids, grandparents, everyone in for $23.99 a month. No per-person charge, no extra fees for more photos." },
        { strong: "Kids' photos stay private.", text: "No cloud account for the kids, no ads, no tracking. Their photos live on your family's devices, not on a server you do not control." },
        { strong: "Share securely, anywhere.", text: "Share a whole collection over a live, encrypted link. Guests see only what you allow." },
        { strong: "Always in sync.", text: "Everyone's library stays in lockstep across every device, even on mobile data." },
        { strong: "Everything in Pro, for everyone.", text: "Hosted relay with zero setup, live person sharing, early access, priority support, for all 6 members." },
      ],
      faqTitle: "Questions",
      faqs: [
        { q: "Is Family ready yet?", a: "Not yet. Join the waitlist and we will email you the moment it is ready, plus an early-bird discount." },
        { q: "How many people can join?", a: "Up to 6 members." },
        { q: "How do members join?", a: "Members join by invitation from the plan owner." },
        { q: "Where are our photos stored?", a: "On your devices. Siegu is local-first: no cloud, no uploads. Family sharing uses the same encrypted, device-to-device sharing as Pro." },
        { q: "Can I cancel?", a: "Yes, anytime. You keep Free forever, including your library." },
        { q: "What happens to photos already shared if we cancel?", a: "Photos already shared stay on the recipient, like any backup. Sharing new photos stops." },
      ],
      ctaLabel: "Join the Family waitlist and get an early-bird discount",
      ctaSource: "family",
      closing: "Family is coming soon. Meanwhile, <a href=\"download.html\">download Siegu free</a> and try the private library for yourself, or see <a href=\"pricing.html\">what Pro includes</a>.",
    },
    nl: {
      title: "Siegu voor gezinnen: één plan, het hele gezin, geen cloud",
      description: "Siegu Family komt eraan: één plan, tot 6 leden, $23,99 per maand, alles van Pro inbegrepen. Deel je familiebibliotheek zonder cloudaccount en zonder uploads. Schrijf je in voor de wachtlijst en krijg een early-bird korting.",
      introTitle: "Familiefoto's horen niet op de server van een vreemde",
      introParas: [
        "Deel samen één bibliotheek, kinderen, grootouders, iedereen, zonder Google-account, zonder uploads en zonder server van een vreemde die je familiefoto's bewaart. Je foto's blijven op je eigen apparaten.",
        "Family is één plan voor het hele gezin. Iedereen krijgt alles van Pro, de bibliotheek blijft op elk apparaat in sync, en leden doen mee op uitnodiging. Het is er nog niet. Schrijf je in voor de wachtlijst en we mailen je zodra het er is, met een early-bird korting.",
      ],
      benefitsTitle: "Wat Family je geeft",
      benefits: [
        { strong: "Tot 6 leden, één prijs.", text: "Mama, papa, kinderen, grootouders, iedereen erbij voor $23,99 per maand. Geen kosten per persoon, geen extra kosten voor meer foto's." },
        { strong: "Foto's van kinderen blijven privé.", text: "Geen cloudaccount voor de kinderen, geen advertenties, geen tracking. Hun foto's leven op de apparaten van je gezin, niet op een server die je niet beheert." },
        { strong: "Deel veilig, overal.", text: "Deel een hele collectie via een live, versleutelde link. Gasten zien alleen wat jij toestaat." },
        { strong: "Altijd in sync.", text: "De bibliotheek van iedereen blijft op elk apparaat gelijk, ook op mobiele data." },
        { strong: "Alles van Pro, voor iedereen.", text: "Gehoste relay zonder installatie, live delen per persoon, vroege toegang, prioriteitssupport, voor alle 6 leden." },
      ],
      faqTitle: "Vragen",
      faqs: [
        { q: "Is Family er al?", a: "Nog niet. Schrijf je in voor de wachtlijst en we mailen je zodra het er is, met een early-bird korting." },
        { q: "Hoeveel mensen kunnen meedoen?", a: "Tot 6 leden." },
        { q: "Hoe doen leden mee?", a: "Leden doen mee op uitnodiging van de eigenaar van het plan." },
        { q: "Waar worden onze foto's bewaard?", a: "Op je eigen apparaten. Siegu is local-first: geen cloud, geen uploads. Family delen gebruikt hetzelfde versleutelde delen van apparaat naar apparaat als Pro." },
        { q: "Kan ik opzeggen?", a: "Ja, wanneer je wilt. Je houdt Free voor altijd, inclusief je bibliotheek." },
        { q: "Wat gebeurt er met foto's die al gedeeld zijn als we opzeggen?", a: "Foto's die al gedeeld zijn blijven bij de ontvanger, zoals elke back-up. Nieuwe foto's delen stopt." },
      ],
      ctaLabel: "Schrijf je in voor de Family-wachtlijst en krijg een early-bird korting",
      ctaSource: "family",
      closing: "Family komt eraan. Download ondertussen <a href=\"download.html\">Siegu gratis</a> en probeer de private bibliotheek zelf, of bekijk <a href=\"pricing.html\">wat Pro inhoudt</a>.",
    },
    fr: {
      title: "Siegu pour les familles : un seul forfait, toute la famille, aucun cloud",
      description: "Siegu Family arrive bientôt : un seul forfait, jusqu'à 6 membres, 23,99 $ par mois, tout Pro inclus. Partagez la bibliothèque de votre famille sans compte cloud et sans mise en ligne. Inscrivez-vous sur la liste d'attente pour une remise de lancement.",
      introTitle: "Les photos de famille ne devraient pas vivre sur le serveur d'un étranger",
      introParas: [
        "Partagez une seule bibliothèque ensemble, enfants, grands-parents, tout le monde, sans compte Google, sans mise en ligne et sans serveur étranger qui conserve vos photos de famille. Vos photos restent sur vos appareils.",
        "Family est un seul forfait pour tout le foyer. Tout le monde profite de tout Pro, la bibliothèque reste synchronisée sur chaque appareil, et les membres rejoignent sur invitation. Ce n'est pas encore prêt. Inscrivez-vous sur la liste d'attente et nous vous préviendrons dès que ce sera le cas, avec une remise de lancement.",
      ],
      benefitsTitle: "Ce que Family vous donne",
      benefits: [
        { strong: "Jusqu'à 6 membres, un seul prix.", text: "Maman, papa, enfants, grands-parents, tout le monde pour 23,99 $ par mois. Pas de frais par personne, pas de frais supplémentaires pour plus de photos." },
        { strong: "Les photos des enfants restent privées.", text: "Pas de compte cloud pour les enfants, pas de publicité, pas de suivi. Leurs photos vivent sur les appareils de votre famille, pas sur un serveur que vous ne contrôlez pas." },
        { strong: "Partagez en sécurité, partout.", text: "Partagez toute une collection via un lien live chiffré. Les invités ne voient que ce que vous autorisez." },
        { strong: "Toujours synchronisé.", text: "La bibliothèque de chacun reste à jour sur chaque appareil, même sur les données mobiles." },
        { strong: "Tout Pro, pour tout le monde.", text: "Relais hébergé sans aucune configuration, partage en direct par personne, accès anticipé, support prioritaire, pour les 6 membres." },
      ],
      faqTitle: "Questions",
      faqs: [
        { q: "Family est-il déjà disponible ?", a: "Pas encore. Inscrivez-vous sur la liste d'attente et nous vous préviendrons dès que ce sera prêt, avec une remise de lancement." },
        { q: "Combien de personnes peuvent participer ?", a: "Jusqu'à 6 membres." },
        { q: "Comment les membres rejoignent-ils ?", a: "Les membres rejoignent sur invitation du propriétaire du forfait." },
        { q: "Où sont stockées nos photos ?", a: "Sur vos appareils. Siegu est local-first : aucun cloud, aucune mise en ligne. Le partage Family utilise le même partage chiffré d'appareil à appareil que Pro." },
        { q: "Puis-je résilier ?", a: "Oui, à tout moment. Vous gardez Free pour toujours, y compris votre bibliothèque." },
        { q: "Que deviennent les photos déjà partagées si nous résilions ?", a: "Les photos déjà partagées restent chez le destinataire, comme n'importe quelle sauvegarde. Le partage de nouvelles photos s'arrête." },
      ],
      ctaLabel: "Rejoignez la liste d'attente Family et profitez d'une remise de lancement",
      ctaSource: "family",
      closing: "Family arrive bientôt. En attendant, <a href=\"download.html\">téléchargez Siegu gratuitement</a> et essayez la bibliothèque privée par vous-même, ou voyez <a href=\"pricing.html\">ce que Pro comprend</a>.",
    },
    es: {
      title: "Siegu para familias: un solo plan, toda la familia, sin nube",
      description: "Siegu Family llega pronto: un solo plan, hasta 6 miembros, 23,99 $ al mes, todo Pro incluido. Comparte la biblioteca de tu familia sin cuenta en la nube y sin subidas. Apúntate a la lista de espera y consigue un descuento de lanzamiento.",
      introTitle: "Las fotos de familia no deberían vivir en el servidor de un extraño",
      introParas: [
        "Compartan una sola biblioteca, hijos, abuelos, todos, sin cuenta de Google, sin subidas y sin un servidor ajeno que guarde las fotos de tu familia. Tus fotos se quedan en tus dispositivos.",
        "Family es un solo plan para toda la familia. Todos tienen todo Pro, la biblioteca se mantiene sincronizada en cada dispositivo y los miembros se unen por invitación. Todavía no está listo. Apúntate a la lista de espera y te avisaremos en cuanto lo esté, con un descuento de lanzamiento.",
      ],
      benefitsTitle: "Lo que te da Family",
      benefits: [
        { strong: "Hasta 6 miembros, un solo precio.", text: "Mamá, papá, hijos, abuelos, todos por 23,99 $ al mes. Sin cargo por persona, sin cargos extra por más fotos." },
        { strong: "Las fotos de los niños se mantienen privadas.", text: "Sin cuenta en la nube para los niños, sin anuncios, sin seguimiento. Sus fotos viven en los dispositivos de tu familia, no en un servidor que no controlas." },
        { strong: "Comparte con seguridad, en cualquier lugar.", text: "Comparte una colección entera con un enlace en vivo y cifrado. Los invitados solo ven lo que tú permitas." },
        { strong: "Siempre sincronizado.", text: "La biblioteca de todos se mantiene al día en cada dispositivo, incluso con datos móviles." },
        { strong: "Todo Pro, para todos.", text: "Relé alojado sin configuración, compartir en vivo por persona, acceso anticipado, soporte prioritario, para los 6 miembros." },
      ],
      faqTitle: "Preguntas",
      faqs: [
        { q: "¿Family ya está listo?", a: "Todavía no. Apúntate a la lista de espera y te avisaremos en cuanto esté listo, con un descuento de lanzamiento." },
        { q: "¿Cuántas personas pueden unirse?", a: "Hasta 6 miembros." },
        { q: "¿Cómo se unen los miembros?", a: "Los miembros se unen por invitación del titular del plan." },
        { q: "¿Dónde se guardan nuestras fotos?", a: "En tus dispositivos. Siegu es local-first: sin nube, sin subidas. Compartir en Family usa el mismo sistema cifrado de dispositivo a dispositivo que Pro." },
        { q: "¿Puedo cancelar?", a: "Sí, cuando quieras. Te quedas con Free para siempre, incluida tu biblioteca." },
        { q: "¿Qué pasa con las fotos ya compartidas si cancelamos?", a: "Las fotos ya compartidas se quedan en el destinatario, como cualquier copia de seguridad. Dejarán de compartirse fotos nuevas." },
      ],
      ctaLabel: "Apúntate a la lista de espera de Family y consigue un descuento de lanzamiento",
      ctaSource: "family",
      closing: "Family llega pronto. Mientras tanto, <a href=\"download.html\">descarga Siegu gratis</a> y prueba la biblioteca privada por ti mismo, o mira <a href=\"pricing.html\">qué incluye Pro</a>.",
    },
    pap: {
      title: "Siegu pa famia: un plan, henter famia, sin cloud",
      description: "Siegu Family ta biniendo pronto: un plan, te 6 miembro, $23.99 pa luna, tur kos di Pro inkluí. Kompartí biblioteka di bo famia sin kuenta di cloud y sin upload. Inskribí riba e lista di espera pa un diskonto di lansamentu.",
      introTitle: "Potrètnan di famia no mester biba riba server di un straño",
      introParas: [
        "Kompartí un biblioteka huntu, yu, welo, tur hende, sin kuenta di Google, sin upload, y sin un server straño ku ta warda bo potrètnan di famia. Bo potrètnan ta keda riba bo mes aparatonan.",
        "Family ta un plan pa henter famia. Tur hende ta haña tur kos di Pro, e biblioteka ta keda sinkronisá riba tur aparato, y miembro ta drenta pa invitashon. E no ta kla ainda. Inskribí riba e lista di espera y nos lo mail bo ora e ta kla, ku un diskonto di lansamentu.",
      ],
      benefitsTitle: "Kiko Family ta dunabu",
      benefits: [
        { strong: "Te 6 miembro, un preis.", text: "Mama, tata, yu, welo, tur hende pa $23.99 pa luna. Sin pago pa persona, sin pago èkstra pa mas potrèt." },
        { strong: "Potrètnan di yu ta keda privá.", text: "Sin kuenta di cloud pa e yunan, sin propaganda, sin tracking. Nan potrètnan ta biba riba aparatonan di bo famia, no riba un server ku bo no ta kontrolá." },
        { strong: "Kompartí sigur, tur kaminda.", text: "Kompartí un kolekshon kompletu ku un link live y sifrá. Bishitante ta mira solamente loke bo ta permití." },
        { strong: "Semper sinkronisá.", text: "Biblioteka di tur hende ta keda meskos riba tur aparato, asta riba data mobil." },
        { strong: "Tur kos di Pro, pa tur hende.", text: "Relay hostiá sin setup, kompartí live pa persona, akseso trempan, sosten ku prioridat, pa tur 6 miembro." },
      ],
      faqTitle: "Pregunta",
      faqs: [
        { q: "Family ta kla kaba?", a: "Ainda no. Inskribí riba e lista di espera y nos lo mail bo ora e ta kla, ku un diskonto di lansamentu." },
        { q: "Kuantu hende por drenta?", a: "Te 6 miembro." },
        { q: "Kon miembro ta drenta?", a: "Miembro ta drenta pa invitashon di e doño di e plan." },
        { q: "Unda nos potrètnan ta wòrdu wardá?", a: "Riba bo aparatonan. Siegu ta local-first: sin cloud, sin upload. Kompartí di Family ta usa e mesun sistema sifrá di aparato pa aparato ku Pro." },
        { q: "Mi por kanselá?", a: "Si, ora bo ke. Bo ta keda ku Free pa semper, inkluyendo bo biblioteka." },
        { q: "Kiko ta pasa ku potrètnan ku a wòrdu kompartí kaba si nos kanselá?", a: "Potrètnan ku a wòrdu kompartí kaba ta keda serka e risibidó, manera kualke backup. Kompartí potrèt nobo ta stop." },
      ],
      ctaLabel: "Inskribí riba e lista di espera di Family y haña un diskonto di lansamentu",
      ctaSource: "family",
      closing: "Family ta biniendo pronto. Mientras, <a href=\"download.html\">download Siegu grátis</a> y purba e biblioteka privá bo mes, òf wak <a href=\"pricing.html\">kiko Pro ta inkluí</a>.",
    },
    de: {
      title: "Siegu für Familien: ein Tarif, der ganze Haushalt, keine Cloud",
      description: "Siegu Family kommt bald: ein Tarif, bis zu 6 Mitglieder, 23,99 $ im Monat, alles von Pro inklusive. Teile die Familienbibliothek ohne Cloud-Konto und ohne Uploads. Trag dich in die Warteliste ein und sichere dir einen Frühbucherrabatt.",
      introTitle: "Familienfotos sollten nicht auf dem Server eines Fremden leben",
      introParas: [
        "Teilt eine Bibliothek gemeinsam, Kinder, Großeltern, alle, ohne Google-Konto, ohne Uploads und ohne fremden Server, der eure Familienfotos speichert. Eure Fotos bleiben auf euren Geräten.",
        "Family ist ein Tarif für den ganzen Haushalt. Alle bekommen alles von Pro, die Bibliothek bleibt auf jedem Gerät synchron, und Mitglieder kommen per Einladung dazu. Es ist noch nicht fertig. Trag dich in die Warteliste ein und wir mailen dir, sobald es so weit ist, mit einem Frühbucherrabatt.",
      ],
      benefitsTitle: "Was Family dir gibt",
      benefits: [
        { strong: "Bis zu 6 Mitglieder, ein Preis.", text: "Mama, Papa, Kinder, Großeltern, alle dabei für 23,99 $ im Monat. Keine Kosten pro Person, keine Extrakosten für mehr Fotos." },
        { strong: "Kinderfotos bleiben privat.", text: "Kein Cloud-Konto für die Kinder, keine Werbung, kein Tracking. Ihre Fotos leben auf den Geräten deiner Familie, nicht auf einem Server, den du nicht kontrollierst." },
        { strong: "Sicher teilen, überall.", text: "Teile eine ganze Sammlung über einen Live-Link mit Verschlüsselung. Gäste sehen nur, was du erlaubst." },
        { strong: "Immer synchron.", text: "Die Bibliothek aller bleibt auf jedem Gerät auf dem gleichen Stand, auch über mobile Daten." },
        { strong: "Alles von Pro, für alle.", text: "Gehostetes Relay ohne Einrichtung, Live-Teilen pro Person, früher Zugang, vorrangiger Support, für alle 6 Mitglieder." },
      ],
      faqTitle: "Fragen",
      faqs: [
        { q: "Ist Family schon fertig?", a: "Noch nicht. Trag dich in die Warteliste ein und wir mailen dir, sobald es fertig ist, mit einem Frühbucherrabatt." },
        { q: "Wie viele Personen können mitmachen?", a: "Bis zu 6 Mitglieder." },
        { q: "Wie kommen Mitglieder dazu?", a: "Mitglieder kommen per Einladung des Tarifinhabers dazu." },
        { q: "Wo werden unsere Fotos gespeichert?", a: "Auf euren Geräten. Siegu ist local-first: keine Cloud, keine Uploads. Das Teilen in Family nutzt das gleiche verschlüsselte Teilen von Gerät zu Gerät wie Pro." },
        { q: "Kann ich kündigen?", a: "Ja, jederzeit. Du behältst Free für immer, inklusive deiner Bibliothek." },
        { q: "Was passiert mit bereits geteilten Fotos, wenn wir kündigen?", a: "Bereits geteilte Fotos bleiben beim Empfänger, wie jedes Backup. Das Teilen neuer Fotos stoppt." },
      ],
      ctaLabel: "Trag dich in die Family-Warteliste ein und sichere dir einen Frühbucherrabatt",
      ctaSource: "family",
      closing: "Family kommt bald. Lade dir bis dahin <a href=\"download.html\">Siegu kostenlos herunter</a> und probiere die private Bibliothek selbst aus, oder sieh dir an, <a href=\"pricing.html\">was Pro enthält</a>.",
    },
    it: {
      title: "Siegu per le famiglie: un solo piano, tutta la famiglia, nessun cloud",
      description: "Siegu Family arriva presto: un solo piano, fino a 6 membri, 23,99 $ al mese, tutto Pro incluso. Condividi la libreria della tua famiglia senza account cloud e senza caricamenti. Iscriviti alla lista d'attesa e ottieni uno sconto di lancio.",
      introTitle: "Le foto di famiglia non dovrebbero vivere sul server di un estraneo",
      introParas: [
        "Condividete un'unica libreria insieme, figli, nonni, tutti, senza account Google, senza caricamenti e senza un server estraneo che conserva le foto della vostra famiglia. Le vostre foto restano sui vostri dispositivi.",
        "Family è un solo piano per tutta la famiglia. Tutti ottengono tutto Pro, la libreria resta sincronizzata su ogni dispositivo e i membri entrano su invito. Non è ancora pronto. Iscriviti alla lista d'attesa e ti scriveremo appena sarà pronto, con uno sconto di lancio.",
      ],
      benefitsTitle: "Cosa ti dà Family",
      benefits: [
        { strong: "Fino a 6 membri, un solo prezzo.", text: "Mamma, papà, figli, nonni, tutti per 23,99 $ al mese. Nessun costo a persona, nessun costo extra per più foto." },
        { strong: "Le foto dei bambini restano private.", text: "Nessun account cloud per i bambini, nessuna pubblicità, nessun tracciamento. Le loro foto vivono sui dispositivi della tua famiglia, non su un server che non controlli." },
        { strong: "Condividi in sicurezza, ovunque.", text: "Condividi un'intera collezione con un link live crittografato. Gli ospiti vedono solo ciò che permetti." },
        { strong: "Sempre sincronizzato.", text: "La libreria di tutti resta aggiornata su ogni dispositivo, anche con i dati mobili." },
        { strong: "Tutto Pro, per tutti.", text: "Relay ospitato senza configurazione, condivisione live per persona, accesso anticipato, supporto prioritario, per tutti i 6 membri." },
      ],
      faqTitle: "Domande",
      faqs: [
        { q: "Family è già pronto?", a: "Non ancora. Iscriviti alla lista d'attesa e ti scriveremo appena sarà pronto, con uno sconto di lancio." },
        { q: "Quante persone possono partecipare?", a: "Fino a 6 membri." },
        { q: "Come entrano i membri?", a: "I membri entrano su invito del titolare del piano." },
        { q: "Dove sono archiviate le nostre foto?", a: "Sui vostri dispositivi. Siegu è local-first: nessun cloud, nessun caricamento. La condivisione Family usa la stessa condivisione crittografata da dispositivo a dispositivo di Pro." },
        { q: "Posso disdire?", a: "Sì, quando vuoi. Tieni Free per sempre, inclusa la tua libreria." },
        { q: "Cosa succede alle foto già condivise se disdiciamo?", a: "Le foto già condivise restano al destinatario, come qualsiasi backup. La condivisione di nuove foto si ferma." },
      ],
      ctaLabel: "Iscriviti alla lista d'attesa Family e ottieni uno sconto di lancio",
      ctaSource: "family",
      closing: "Family arriva presto. Nel frattempo, <a href=\"download.html\">scarica Siegu gratis</a> e prova la libreria privata da solo, oppure guarda <a href=\"pricing.html\">cosa include Pro</a>.",
    },
    pt: {
      title: "Siegu para famílias: um só plano, toda a família, sem nuvem",
      description: "O Siegu Family chega em breve: um só plano, até 6 membros, 23,99 $ por mês, tudo Pro incluído. Partilha a biblioteca da tua família sem conta na nuvem e sem carregamentos. Junta-te à lista de espera e garante um desconto de lançamento.",
      introTitle: "As fotos de família não deviam viver no servidor de um estranho",
      introParas: [
        "Partilhem uma só biblioteca, filhos, avós, todos, sem conta Google, sem carregamentos e sem um servidor estranho a guardar as fotos da vossa família. As vossas fotos ficam nos vossos dispositivos.",
        "O Family é um só plano para toda a família. Todos têm tudo Pro, a biblioteca mantém-se sincronizada em cada dispositivo e os membros entram por convite. Ainda não está pronto. Junta-te à lista de espera e enviamos-te um email assim que estiver, com um desconto de lançamento.",
      ],
      benefitsTitle: "O que o Family te dá",
      benefits: [
        { strong: "Até 6 membros, um só preço.", text: "Mãe, pai, filhos, avós, todos por 23,99 $ por mês. Sem custo por pessoa, sem custos extra por mais fotos." },
        { strong: "As fotos das crianças ficam privadas.", text: "Sem conta na nuvem para as crianças, sem anúncios, sem seguimento. As fotos deles vivem nos dispositivos da tua família, não num servidor que não controlas." },
        { strong: "Partilha em segurança, em qualquer lugar.", text: "Partilha uma coleção inteira com uma ligação em direto e cifrada. Os convidados só veem o que tu permitires." },
        { strong: "Sempre sincronizado.", text: "A biblioteca de todos mantém-se atualizada em cada dispositivo, mesmo com dados móveis." },
        { strong: "Tudo Pro, para todos.", text: "Relay alojado sem configuração, partilha em direto por pessoa, acesso antecipado, apoio prioritário, para os 6 membros." },
      ],
      faqTitle: "Perguntas",
      faqs: [
        { q: "O Family já está pronto?", a: "Ainda não. Junta-te à lista de espera e enviamos-te um email assim que estiver pronto, com um desconto de lançamento." },
        { q: "Quantas pessoas podem entrar?", a: "Até 6 membros." },
        { q: "Como entram os membros?", a: "Os membros entram por convite do titular do plano." },
        { q: "Onde ficam guardadas as nossas fotos?", a: "Nos vossos dispositivos. O Siegu é local-first: sem nuvem, sem carregamentos. A partilha no Family usa a mesma partilha cifrada de dispositivo para dispositivo do Pro." },
        { q: "Posso cancelar?", a: "Sim, quando quiseres. Ficas com o Free para sempre, incluindo a tua biblioteca." },
        { q: "O que acontece às fotos já partilhadas se cancelarmos?", a: "As fotos já partilhadas ficam com o destinatário, como qualquer cópia de segurança. A partilha de fotos novas para." },
      ],
      ctaLabel: "Junta-te à lista de espera do Family e garante um desconto de lançamento",
      ctaSource: "family",
      closing: "O Family chega em breve. Entretanto, <a href=\"download.html\">descarrega o Siegu grátis</a> e experimenta a biblioteca privada por ti mesmo, ou vê <a href=\"pricing.html\">o que o Pro inclui</a>.",
    },
  },
  'photographers.html': {
    en: {
      title: "Siegu for photographers: your library, your clients, no cloud in between",
      description: "A private photo library for working photographers, coming soon. Find any shot in seconds with on-device AI and share a set with a client over a live encrypted link, no client account, no upload. Join the waitlist.",
      introTitle: "Your photos should not live on someone else's server",
      introParas: [
        "A private photo library for working photographers. Find any shot in seconds with on-device AI, and share a set with a client without uploading it to a third party.",
        "There is no photographer plan yet, and no price yet. This page is a waitlist while we shape the plan. Join it and you will be first to hear when it is ready, and what it includes.",
      ],
      benefitsTitle: "What photographers get",
      benefits: [
        { strong: "Find any shot in seconds.", text: "Search \"beach in 2021\", a client's name, or a place. On-device AI searches millions of photos instantly, with no upload." },
        { strong: "Share a set without uploading it.", text: "Send a client a live, encrypted link to a collection. They see only what you allow. No third-party gallery, no client account." },
        { strong: "Your library stays yours.", text: "No cloud, no storage bill that grows with every shoot. Your photos live on your machine." },
        { strong: "Works offline.", text: "On a plane, on location, in a cabin. Your library is local, so it works anywhere." },
        { strong: "Private by design.", text: "Your photos and your clients' photos never leave your device. No servers, no cloud, no uploads. Ever." },
      ],
      faqTitle: "Questions",
      faqs: [
        { q: "Is there a photographer plan yet?", a: "Not yet. This page is a waitlist while we shape the plan. Join it and we will tell you first when it is ready, and what it costs." },
        { q: "Do my clients need Siegu?", a: "No. They open a live, encrypted link in the browser." },
        { q: "What if I shoot 100,000 photos a year?", a: "No extra fees for more photos. Siegu is local-first, so your storage is your own drive." },
        { q: "Will my photos ever be uploaded?", a: "No. Your photos and your clients' photos stay on your device. Sharing works over a live encrypted link, not an upload." },
      ],
      ctaLabel: "Join the photographer waitlist",
      ctaSource: "photographer",
      closing: "Coming soon. Meanwhile, <a href=\"download.html\">download Siegu free</a> and see how fast on-device search feels, or read <a href=\"compare.html\">how Siegu compares with Google Photos</a>.",
    },
    nl: {
      title: "Siegu voor fotografen: je bibliotheek, je klanten, geen cloud ertussen",
      description: "Een private fotobibliotheek voor werkende fotografen, binnenkort beschikbaar. Vind elke foto in seconden met AI op je apparaat en deel een set met een klant via een live versleutelde link, zonder klantaccount, zonder upload. Schrijf je in voor de wachtlijst.",
      introTitle: "Je foto's horen niet op de server van iemand anders",
      introParas: [
        "Een private fotobibliotheek voor werkende fotografen. Vind elke foto in seconden met AI op je apparaat en deel een set met een klant zonder hem naar een derde partij te uploaden.",
        "Er is nog geen fotografenplan, en ook nog geen prijs. Deze pagina is een wachtlijst terwijl we het plan vormgeven. Schrijf je in en je hoort als eerste wanneer het er is, en wat het inhoudt.",
      ],
      benefitsTitle: "Wat fotografen krijgen",
      benefits: [
        { strong: "Vind elke foto in seconden.", text: "Zoek \"strand in 2021\", de naam van een klant of een plek. AI op je apparaat doorzoekt miljoenen foto's direct, zonder upload." },
        { strong: "Deel een set zonder te uploaden.", text: "Stuur een klant een live, versleutelde link naar een collectie. Ze zien alleen wat jij toestaat. Geen galerie van een derde partij, geen klantaccount." },
        { strong: "Je bibliotheek blijft van jou.", text: "Geen cloud, geen opslagrekening die groeit met elke shoot. Je foto's leven op je eigen machine." },
        { strong: "Werkt offline.", text: "In het vliegtuig, op locatie, in een huisje. Je bibliotheek is lokaal, dus hij werkt overal." },
        { strong: "Privé van opzet.", text: "Je foto's en de foto's van je klanten verlaten je apparaat nooit. Geen servers, geen cloud, geen uploads. Nooit." },
      ],
      faqTitle: "Vragen",
      faqs: [
        { q: "Is er al een fotografenplan?", a: "Nog niet. Deze pagina is een wachtlijst terwijl we het plan vormgeven. Schrijf je in en we laten je als eerste weten wanneer het er is, en wat het kost." },
        { q: "Hebben mijn klanten Siegu nodig?", a: "Nee. Ze openen een live, versleutelde link in de browser." },
        { q: "Wat als ik 100.000 foto's per jaar maak?", a: "Geen extra kosten voor meer foto's. Siegu is local-first, dus je opslag is je eigen schijf." },
        { q: "Worden mijn foto's ooit geüpload?", a: "Nee. Je foto's en die van je klanten blijven op je apparaat. Delen werkt via een live versleutelde link, niet via een upload." },
      ],
      ctaLabel: "Schrijf je in voor de fotografenwachtlijst",
      ctaSource: "photographer",
      closing: "Binnenkort beschikbaar. Download ondertussen <a href=\"download.html\">Siegu gratis</a> en ervaar hoe snel zoeken op je apparaat voelt, of lees <a href=\"compare.html\">hoe Siegu zich verhoudt tot Google Photos</a>.",
    },
    fr: {
      title: "Siegu pour les photographes : votre bibliothèque, vos clients, aucun cloud entre les deux",
      description: "Une photothèque privée pour les photographes professionnels, bientôt disponible. Trouvez n'importe quelle photo en quelques secondes avec l'IA sur votre appareil et partagez une sélection avec un client via un lien live chiffré, sans compte client, sans mise en ligne. Inscrivez-vous sur la liste d'attente.",
      introTitle: "Vos photos ne devraient pas vivre sur le serveur de quelqu'un d'autre",
      introParas: [
        "Une photothèque privée pour les photographes professionnels. Trouvez n'importe quelle photo en quelques secondes avec l'IA sur votre appareil, et partagez une sélection avec un client sans la mettre en ligne chez un tiers.",
        "Il n'y a pas encore de formule photographe, ni de prix. Cette page est une liste d'attente pendant que nous construisons la formule. Inscrivez-vous et vous serez les premiers informés quand elle sera prête, et de ce qu'elle comprend.",
      ],
      benefitsTitle: "Ce que les photographes obtiennent",
      benefits: [
        { strong: "Trouvez n'importe quelle photo en quelques secondes.", text: "Cherchez « plage en 2021 », le nom d'un client ou un lieu. L'IA sur votre appareil fouille des millions de photos instantanément, sans mise en ligne." },
        { strong: "Partagez une sélection sans la mettre en ligne.", text: "Envoyez à un client un lien live chiffré vers une collection. Il ne voit que ce que vous autorisez. Pas de galerie tierce, pas de compte client." },
        { strong: "Votre bibliothèque reste à vous.", text: "Aucun cloud, aucune facture de stockage qui grandit à chaque séance. Vos photos vivent sur votre machine." },
        { strong: "Fonctionne hors ligne.", text: "Dans l'avion, sur place, dans un chalet. Votre bibliothèque est locale, donc elle fonctionne partout." },
        { strong: "Privé par conception.", text: "Vos photos et celles de vos clients ne quittent jamais votre appareil. Aucun serveur, aucun cloud, aucune mise en ligne. Jamais." },
      ],
      faqTitle: "Questions",
      faqs: [
        { q: "Y a-t-il déjà une formule photographe ?", a: "Pas encore. Cette page est une liste d'attente pendant que nous construisons la formule. Inscrivez-vous et nous vous dirons en premier quand elle sera prête, et ce qu'elle coûtera." },
        { q: "Mes clients ont-ils besoin de Siegu ?", a: "Non. Ils ouvrent un lien live chiffré dans le navigateur." },
        { q: "Et si je fais 100 000 photos par an ?", a: "Aucun frais supplémentaire pour plus de photos. Siegu est local-first, donc votre stockage, c'est votre propre disque." },
        { q: "Mes photos seront-elles un jour mises en ligne ?", a: "Non. Vos photos et celles de vos clients restent sur votre appareil. Le partage passe par un lien live chiffré, pas par une mise en ligne." },
      ],
      ctaLabel: "Rejoignez la liste d'attente photographes",
      ctaSource: "photographer",
      closing: "Bientôt disponible. En attendant, <a href=\"download.html\">téléchargez Siegu gratuitement</a> et voyez comme la recherche sur appareil est rapide, ou lisez <a href=\"compare.html\">comment Siegu se compare à Google Photos</a>.",
    },
    es: {
      title: "Siegu para fotógrafos: tu biblioteca, tus clientes, sin nube de por medio",
      description: "Una biblioteca privada para fotógrafos profesionales, próximamente. Encuentra cualquier foto en segundos con IA en tu dispositivo y comparte una selección con un cliente con un enlace en vivo y cifrado, sin cuenta de cliente, sin subidas. Apúntate a la lista de espera.",
      introTitle: "Tus fotos no deberían vivir en el servidor de otra persona",
      introParas: [
        "Una biblioteca privada para fotógrafos profesionales. Encuentra cualquier foto en segundos con IA en tu dispositivo y comparte una selección con un cliente sin subirla a un tercero.",
        "Todavía no hay un plan para fotógrafos, ni precio. Esta página es una lista de espera mientras damos forma al plan. Apúntate y serás el primero en saber cuándo esté listo, y qué incluye.",
      ],
      benefitsTitle: "Lo que obtienen los fotógrafos",
      benefits: [
        { strong: "Encuentra cualquier foto en segundos.", text: "Busca \"playa en 2021\", el nombre de un cliente o un lugar. La IA en tu dispositivo busca entre millones de fotos al instante, sin subidas." },
        { strong: "Comparte una selección sin subirla.", text: "Envía a un cliente un enlace en vivo y cifrado a una colección. Solo ve lo que tú permitas. Sin galería de terceros, sin cuenta de cliente." },
        { strong: "Tu biblioteca sigue siendo tuya.", text: "Sin nube, sin factura de almacenamiento que crece con cada sesión. Tus fotos viven en tu máquina." },
        { strong: "Funciona sin conexión.", text: "En el avión, en exteriores, en una cabaña. Tu biblioteca es local, así que funciona en cualquier lugar." },
        { strong: "Privado por diseño.", text: "Tus fotos y las de tus clientes nunca salen de tu dispositivo. Sin servidores, sin nube, sin subidas. Nunca." },
      ],
      faqTitle: "Preguntas",
      faqs: [
        { q: "¿Ya existe un plan para fotógrafos?", a: "Todavía no. Esta página es una lista de espera mientras damos forma al plan. Apúntate y te diremos primero cuándo esté listo, y cuánto costará." },
        { q: "¿Mis clientes necesitan Siegu?", a: "No. Abren un enlace en vivo y cifrado en el navegador." },
        { q: "¿Y si hago 100.000 fotos al año?", a: "Sin cargos extra por más fotos. Siegu es local-first, así que tu almacenamiento es tu propio disco." },
        { q: "¿Mis fotos se subirán alguna vez?", a: "No. Tus fotos y las de tus clientes se quedan en tu dispositivo. Compartir funciona con un enlace en vivo y cifrado, no con una subida." },
      ],
      ctaLabel: "Apúntate a la lista de espera de fotógrafos",
      ctaSource: "photographer",
      closing: "Próximamente. Mientras tanto, <a href=\"download.html\">descarga Siegu gratis</a> y comprueba lo rápida que es la búsqueda en tu dispositivo, o lee <a href=\"compare.html\">cómo se compara Siegu con Google Photos</a>.",
    },
    pap: {
      title: "Siegu pa fotógrafo: bo biblioteka, bo klientenan, sin cloud meimei",
      description: "Un biblioteka privá pa fotógrafo profeshonal, ta biniendo pronto. Haña kualke potrèt den algun sekonde ku AI riba bo aparato y kompartí un set ku un kliente ku un link live y sifrá, sin kuenta di kliente, sin upload. Inskribí riba e lista di espera.",
      introTitle: "Bo potrètnan no mester biba riba server di un otro hende",
      introParas: [
        "Un biblioteka privá pa fotógrafo profeshonal. Haña kualke potrèt den algun sekonde ku AI riba bo aparato, y kompartí un set ku un kliente sin upload'é na un terser partido.",
        "No tin un plan pa fotógrafo ainda, y no tin preis ainda. E página akí ta un lista di espera mientras nos ta forma e plan. Inskribí y lo bo ta e promé pa sa ora e ta kla, y kiko e ta inkluí.",
      ],
      benefitsTitle: "Kiko fotógrafo ta haña",
      benefits: [
        { strong: "Haña kualke potrèt den algun sekonde.", text: "Buska \"playa na 2021\", nòmber di un kliente, òf un lugá. AI riba bo aparato ta buska den miones di potrèt mesora, sin upload." },
        { strong: "Kompartí un set sin upload'é.", text: "Manda un kliente un link live y sifrá pa un kolekshon. E ta mira solamente loke bo ta permití. Sin galeria di un terser partido, sin kuenta di kliente." },
        { strong: "Bo biblioteka ta keda di bo.", text: "Sin cloud, sin kuenta di storage ku ta krese ku kada shoot. Bo potrètnan ta biba riba bo mes mashin." },
        { strong: "Ta traha offline.", text: "Den avión, riba lokashon, den un kas. Bo biblioteka ta lokal, p'esey e ta traha tur kaminda." },
        { strong: "Privá pa diseño.", text: "Bo potrètnan y potrètnan di bo klientenan nunka ta sali for di bo aparato. Sin server, sin cloud, sin upload. Nunka." },
      ],
      faqTitle: "Pregunta",
      faqs: [
        { q: "Tin un plan pa fotógrafo kaba?", a: "Ainda no. E página akí ta un lista di espera mientras nos ta forma e plan. Inskribí y nos lo laga bo sa promé ora e ta kla, y kuantu e ta kosta." },
        { q: "Mi klientenan mester di Siegu?", a: "No. Nan ta habri un link live y sifrá den e browser." },
        { q: "Kiko si mi ta saka 100.000 potrèt pa aña?", a: "Sin pago èkstra pa mas potrèt. Siegu ta local-first, p'esey bo storage ta bo mes disko." },
        { q: "Mi potrètnan lo wòrdu upload un dia?", a: "No. Bo potrètnan y potrètnan di bo klientenan ta keda riba bo aparato. Kompartí ta traha ku un link live y sifrá, no ku un upload." },
      ],
      ctaLabel: "Inskribí riba e lista di espera pa fotógrafo",
      ctaSource: "photographer",
      closing: "Ta biniendo pronto. Mientras, <a href=\"download.html\">download Siegu grátis</a> y wak kon lihé buska riba bo aparato ta, òf lesa <a href=\"compare.html\">kon Siegu ta kompará ku Google Photos</a>.",
    },
    de: {
      title: "Siegu für Fotografen: deine Bibliothek, deine Kunden, keine Cloud dazwischen",
      description: "Eine private Fotobibliothek für Berufsfotografen, bald verfügbar. Finde jedes Foto in Sekunden mit KI auf deinem Gerät und teile eine Auswahl mit einem Kunden über einen Live-Link mit Verschlüsselung, ohne Kundenkonto, ohne Upload. Trag dich in die Warteliste ein.",
      introTitle: "Deine Fotos sollten nicht auf dem Server eines anderen leben",
      introParas: [
        "Eine private Fotobibliothek für Berufsfotografen. Finde jedes Foto in Sekunden mit KI auf deinem Gerät und teile eine Auswahl mit einem Kunden, ohne sie bei einem Dritten hochzuladen.",
        "Es gibt noch keinen Tarif für Fotografen und noch keinen Preis. Diese Seite ist eine Warteliste, während wir den Tarif formen. Trag dich ein und du erfährst als Erster, wann er fertig ist und was er enthält.",
      ],
      benefitsTitle: "Was Fotografen bekommen",
      benefits: [
        { strong: "Finde jedes Foto in Sekunden.", text: "Suche \"Strand 2021\", den Namen eines Kunden oder einen Ort. KI auf deinem Gerät durchsucht Millionen von Fotos sofort, ohne Upload." },
        { strong: "Teile eine Auswahl, ohne sie hochzuladen.", text: "Schicke einem Kunden einen Live-Link mit Verschlüsselung zu einer Sammlung. Er sieht nur, was du erlaubst. Keine Galerie eines Dritten, kein Kundenkonto." },
        { strong: "Deine Bibliothek bleibt deine.", text: "Keine Cloud, keine Speicherrechnung, die mit jedem Shooting wächst. Deine Fotos leben auf deiner Maschine." },
        { strong: "Funktioniert offline.", text: "Im Flugzeug, vor Ort, in einer Hütte. Deine Bibliothek ist lokal, also funktioniert sie überall." },
        { strong: "Privat von Grund auf.", text: "Deine Fotos und die Fotos deiner Kunden verlassen dein Gerät nie. Keine Server, keine Cloud, keine Uploads. Nie." },
      ],
      faqTitle: "Fragen",
      faqs: [
        { q: "Gibt es schon einen Tarif für Fotografen?", a: "Noch nicht. Diese Seite ist eine Warteliste, während wir den Tarif formen. Trag dich ein und wir sagen dir als Erstem, wann er fertig ist und was er kostet." },
        { q: "Brauchen meine Kunden Siegu?", a: "Nein. Sie öffnen einen Live-Link mit Verschlüsselung im Browser." },
        { q: "Was, wenn ich 100.000 Fotos im Jahr mache?", a: "Keine Extrakosten für mehr Fotos. Siegu ist local-first, also ist dein Speicher deine eigene Festplatte." },
        { q: "Werden meine Fotos jemals hochgeladen?", a: "Nein. Deine Fotos und die deiner Kunden bleiben auf deinem Gerät. Teilen funktioniert über einen Live-Link mit Verschlüsselung, nicht über einen Upload." },
      ],
      ctaLabel: "Trag dich in die Fotografen-Warteliste ein",
      ctaSource: "photographer",
      closing: "Kommt bald. Lade dir bis dahin <a href=\"download.html\">Siegu kostenlos herunter</a> und sieh, wie schnell die Suche auf deinem Gerät ist, oder lies, <a href=\"compare.html\">wie sich Siegu mit Google Photos vergleicht</a>.",
    },
    it: {
      title: "Siegu per i fotografi: la tua libreria, i tuoi clienti, nessun cloud in mezzo",
      description: "Una libreria fotografica privata per fotografi professionisti, in arrivo. Trova qualsiasi scatto in secondi con l'IA sul tuo dispositivo e condividi una selezione con un cliente con un link live crittografato, senza account cliente, senza caricamenti. Iscriviti alla lista d'attesa.",
      introTitle: "Le tue foto non dovrebbero vivere sul server di qualcun altro",
      introParas: [
        "Una libreria fotografica privata per fotografi professionisti. Trova qualsiasi scatto in secondi con l'IA sul tuo dispositivo e condividi una selezione con un cliente senza caricarla da terzi.",
        "Non c'è ancora un piano per fotografi, né un prezzo. Questa pagina è una lista d'attesa mentre diamo forma al piano. Iscriviti e sarai il primo a sapere quando sarà pronto, e cosa include.",
      ],
      benefitsTitle: "Cosa ottengono i fotografi",
      benefits: [
        { strong: "Trova qualsiasi scatto in secondi.", text: "Cerca \"spiaggia nel 2021\", il nome di un cliente o un luogo. L'IA sul tuo dispositivo cerca tra milioni di foto all'istante, senza caricamenti." },
        { strong: "Condividi una selezione senza caricarla.", text: "Manda a un cliente un link live crittografato a una collezione. Vede solo ciò che permetti. Nessuna galleria di terzi, nessun account cliente." },
        { strong: "La tua libreria resta tua.", text: "Nessun cloud, nessuna bolletta di archiviazione che cresce a ogni servizio. Le tue foto vivono sulla tua macchina." },
        { strong: "Funziona offline.", text: "In aereo, sul posto, in una baita. La tua libreria è locale, quindi funziona ovunque." },
        { strong: "Privato per progettazione.", text: "Le tue foto e quelle dei tuoi clienti non lasciano mai il tuo dispositivo. Nessun server, nessun cloud, nessun caricamento. Mai." },
      ],
      faqTitle: "Domande",
      faqs: [
        { q: "C'è già un piano per fotografi?", a: "Non ancora. Questa pagina è una lista d'attesa mentre diamo forma al piano. Iscriviti e ti diremo per primo quando sarà pronto, e quanto costerà." },
        { q: "I miei clienti hanno bisogno di Siegu?", a: "No. Aprono un link live crittografato nel browser." },
        { q: "E se scatto 100.000 foto all'anno?", a: "Nessun costo extra per più foto. Siegu è local-first, quindi il tuo spazio è il tuo disco." },
        { q: "Le mie foto saranno mai caricate?", a: "No. Le tue foto e quelle dei tuoi clienti restano sul tuo dispositivo. La condivisione passa da un link live crittografato, non da un caricamento." },
      ],
      ctaLabel: "Iscriviti alla lista d'attesa fotografi",
      ctaSource: "photographer",
      closing: "In arrivo. Nel frattempo, <a href=\"download.html\">scarica Siegu gratis</a> e guarda quanto è veloce la ricerca sul tuo dispositivo, oppure leggi <a href=\"compare.html\">come Siegu si confronta con Google Photos</a>.",
    },
    pt: {
      title: "Siegu para fotógrafos: a tua biblioteca, os teus clientes, sem nuvem pelo meio",
      description: "Uma biblioteca privada para fotógrafos profissionais, em breve. Encontra qualquer foto em segundos com IA no teu dispositivo e partilha uma seleção com um cliente com uma ligação em direto e cifrada, sem conta de cliente, sem carregamentos. Junta-te à lista de espera.",
      introTitle: "As tuas fotos não deviam viver no servidor de outra pessoa",
      introParas: [
        "Uma biblioteca privada para fotógrafos profissionais. Encontra qualquer foto em segundos com IA no teu dispositivo e partilha uma seleção com um cliente sem a carregar para terceiros.",
        "Ainda não há um plano para fotógrafos, nem preço. Esta página é uma lista de espera enquanto damos forma ao plano. Junta-te e serás o primeiro a saber quando estiver pronto, e o que inclui.",
      ],
      benefitsTitle: "O que os fotógrafos ganham",
      benefits: [
        { strong: "Encontra qualquer foto em segundos.", text: "Procura \"praia em 2021\", o nome de um cliente ou um lugar. A IA no teu dispositivo procura entre milhões de fotos num instante, sem carregamentos." },
        { strong: "Partilha uma seleção sem a carregar.", text: "Envia a um cliente uma ligação em direto e cifrada para uma coleção. Ele só vê o que tu permitires. Sem galeria de terceiros, sem conta de cliente." },
        { strong: "A tua biblioteca continua a ser tua.", text: "Sem nuvem, sem fatura de armazenamento que cresce a cada sessão. As tuas fotos vivem na tua máquina." },
        { strong: "Funciona offline.", text: "No avião, no local, numa cabana. A tua biblioteca é local, por isso funciona em qualquer lugar." },
        { strong: "Privado por design.", text: "As tuas fotos e as dos teus clientes nunca saem do teu dispositivo. Sem servidores, sem nuvem, sem carregamentos. Nunca." },
      ],
      faqTitle: "Perguntas",
      faqs: [
        { q: "Já existe um plano para fotógrafos?", a: "Ainda não. Esta página é uma lista de espera enquanto damos forma ao plano. Junta-te e dizemos-te primeiro quando estiver pronto, e quanto vai custar." },
        { q: "Os meus clientes precisam do Siegu?", a: "Não. Abrem uma ligação em direto e cifrada no navegador." },
        { q: "E se eu tirar 100.000 fotos por ano?", a: "Sem custos extra por mais fotos. O Siegu é local-first, por isso o teu armazenamento é o teu próprio disco." },
        { q: "As minhas fotos vão ser carregadas alguma vez?", a: "Não. As tuas fotos e as dos teus clientes ficam no teu dispositivo. A partilha funciona com uma ligação em direto e cifrada, não com um carregamento." },
      ],
      ctaLabel: "Junta-te à lista de espera de fotógrafos",
      ctaSource: "photographer",
      closing: "Em breve. Entretanto, <a href=\"download.html\">descarrega o Siegu grátis</a> e vê como é rápida a pesquisa no teu dispositivo, ou lê <a href=\"compare.html\">como o Siegu se compara com o Google Photos</a>.",
    },
  },
  'compare-apple-photos.html': {
    en: {
      title: "Siegu vs Apple Photos, a private photo library with no cloud and no lock-in",
      description: "Apple Photos is great if every device you own is Apple. Siegu keeps your photos and the AI that organizes them on your own device, with no iCloud, no storage bill, and no platform lock-in.",
      introTitle: "The short version",
      introParas: [
        "Apple Photos is on every iPhone, iPad and Mac, and it syncs through iCloud Photos. Your full-resolution originals live in the cloud, your devices keep smaller versions, and you get 5 GB free, shared with backups and files. If you live entirely inside Apple, it is hard to beat.",
        "Siegu is for people who want the same private library with no cloud and no lock-in. Your photos and the AI that organizes them run on your own device, your library lives on your disk, and there is no storage bill that grows with every photo. It runs on Windows, Linux and Android. A Mac build is coming soon.",
      ],
      glanceTitle: "At a glance",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Where your photos live", "iCloud, Apple's cloud", "Only on your device"],
        ["Works on", "iPhone, iPad, Mac (full); Windows (limited); no Android app", "Windows, Linux, Android; Mac coming soon"],
        ["Free storage", "5 GB, shared with backups and files", "Unlimited, your disk"],
        ["Storage bill", "iCloud+ from $0.99/mo for 50 GB", "None, your disk is the limit"],
        ["Face grouping and smart search", "Built into the Photos app", "Built into Siegu, on your device"],
        ["Export / lock-in", "Export from iCloud or move to Google Photos", "Files stay local"],
        ["Open source", "No", "Yes"],
        ["Works offline", "Your library on the device, yes", "Yes, the library is on your device"],
      ],
      bulletsTitle: "Which one fits you",
      bullets: [
        { strong: "Pick Apple Photos if you live inside Apple.", text: "Every device you own is an iPhone, iPad or Mac, and you are happy paying iCloud+ as your library grows. It is already there, it syncs itself, and it just works." },
        { strong: "Pick Siegu if you want no cloud and no lock-in.", text: "Your library on your own machine, private search and face grouping on your device, and no storage bill that grows with every photo. Your photos never leave your disk unless you choose to share them." },
      ],
      closing: "Curious? <a href=\"pricing.html\">See the plans</a> or <a href=\"download.html\">download Siegu for free</a>. Coming from Apple Photos on a Mac? <a href=\"guide-apple-photos.html\">Read the Apple Photos import guide</a>. Also see <a href=\"compare.html\">Siegu vs Google Photos</a>.",
    },
    nl: {
      title: "Siegu vs Apple Photos, een private fotobibliotheek zonder cloud en zonder lock-in",
      description: "Apple Photos is geweldig als elk apparaat dat je hebt van Apple is. Siegu houdt je foto's en de AI die ze organiseert op je eigen apparaat, zonder iCloud, zonder opslagrekening en zonder platform lock-in.",
      introTitle: "De korte versie",
      introParas: [
        "Apple Photos zit op elke iPhone, iPad en Mac, en synchroniseert via iCloud Photos. Je originelen in volle resolutie staan in de cloud, je apparaten houden kleinere versies, en je krijgt 5 GB gratis, gedeeld met back-ups en bestanden. Als je helemaal binnen Apple leeft, is het moeilijk te verslaan.",
        "Siegu is voor mensen die dezelfde private bibliotheek willen zonder cloud en zonder lock-in. Je foto's en de AI die ze organiseert draaien op je eigen apparaat, je bibliotheek staat op je eigen schijf, en er is geen opslagrekening die groeit met elke foto. Werkt op Windows, Linux en Android. Een Mac-versie komt eraan.",
      ],
      glanceTitle: "In één oogopslag",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Waar je foto's wonen", "In iCloud, de cloud van Apple", "Alleen op je eigen apparaat"],
        ["Werkt op", "iPhone, iPad, Mac (volledig); Windows (beperkt); geen Android-app", "Windows, Linux, Android; Mac komt eraan"],
        ["Gratis opslag", "5 GB, gedeeld met back-ups en bestanden", "Onbeperkt, je eigen schijf"],
        ["Opslagrekening", "iCloud+ vanaf $0,99 per maand voor 50 GB", "Geen, je schijf is de limiet"],
        ["Gezichtsgroepering en slim zoeken", "Ingebouwd in de Foto's-app", "Ingebouwd in Siegu, op je apparaat"],
        ["Export / vastzitten", "Export uit iCloud of overstap naar Google Photos", "Bestanden blijven lokaal"],
        ["Open source", "Nee", "Ja"],
        ["Werkt offline", "Je bibliotheek op het apparaat, ja", "Ja, de bibliotheek staat op je apparaat"],
      ],
      bulletsTitle: "Welke past bij jou",
      bullets: [
        { strong: "Kies Apple Photos als je binnen Apple leeft.", text: "Elk apparaat dat je hebt is een iPhone, iPad of Mac, en je betaalt graag iCloud+ naarmate je bibliotheek groeit. Het zit er al in, het synchroniseert zichzelf, en het werkt gewoon." },
        { strong: "Kies Siegu als je geen cloud en geen lock-in wilt.", text: "Je bibliotheek op je eigen machine, privé zoeken en gezichtsgroepering op je apparaat, en geen opslagrekening die groeit met elke foto. Je foto's verlaten je schijf nooit, tenzij je ze zelf deelt." },
      ],
      closing: "Nieuwsgierig? <a href=\"pricing.html\">Bekijk de plannen</a> of <a href=\"download.html\">download Siegu gratis</a>. Kom je van Apple Photos op een Mac? <a href=\"guide-apple-photos.html\">Lees de importhandleiding voor Apple Photos</a>. Zie ook <a href=\"compare.html\">Siegu vs Google Photos</a>.",
    },
    fr: {
      title: "Siegu contre Apple Photos, une photothèque privée sans cloud ni verrouillage",
      description: "Apple Photos est excellent si tous vos appareils sont Apple. Siegu garde vos photos et l'IA qui les organise sur votre propre appareil, sans iCloud, sans facture de stockage et sans verrouillage de plateforme.",
      introTitle: "En résumé",
      introParas: [
        "Apple Photos est installé sur chaque iPhone, iPad et Mac, et se synchronise via iCloud Photos. Vos originaux en pleine résolution sont dans le cloud, vos appareils gardent des versions allégées, et vous avez 5 Go gratuits, partagés avec les sauvegardes et les fichiers. Si vous vivez entièrement chez Apple, il est difficile de faire mieux.",
        "Siegu est fait pour ceux qui veulent la même bibliothèque privée sans cloud et sans verrouillage. Vos photos et l'IA qui les organise tournent sur votre appareil, votre bibliothèque vit sur votre disque, et il n'y a pas de facture de stockage qui grandit à chaque photo. Fonctionne sur Windows, Linux et Android. Une version Mac arrive bientôt.",
      ],
      glanceTitle: "En un coup d'œil",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Où vivent vos photos", "Dans iCloud, le cloud d'Apple", "Uniquement sur votre appareil"],
        ["Fonctionne sur", "iPhone, iPad, Mac (complet) ; Windows (limité) ; pas d'application Android", "Windows, Linux, Android ; Mac bientôt disponible"],
        ["Stockage gratuit", "5 Go, partagés avec les sauvegardes et les fichiers", "Illimité, votre disque"],
        ["Facture de stockage", "iCloud+ dès 0,99 $ par mois pour 50 Go", "Aucune, votre disque est la limite"],
        ["Regroupement par visage et recherche intelligente", "Intégré à l'application Photos", "Intégré à Siegu, sur votre appareil"],
        ["Export / verrouillage", "Export depuis iCloud ou transfert vers Google Photos", "Les fichiers restent locaux"],
        ["Open source", "Non", "Oui"],
        ["Fonctionne hors ligne", "Votre bibliothèque sur l'appareil, oui", "Oui, la bibliothèque est sur votre appareil"],
      ],
      bulletsTitle: "Lequel vous convient",
      bullets: [
        { strong: "Choisissez Apple Photos si vous vivez chez Apple.", text: "Tous vos appareils sont des iPhone, iPad ou Mac, et vous payez volontiers iCloud+ à mesure que votre bibliothèque grandit. Il est déjà là, il se synchronise tout seul, et ça marche." },
        { strong: "Choisissez Siegu si vous ne voulez ni cloud ni verrouillage.", text: "Votre bibliothèque sur votre propre machine, recherche privée et regroupement par visage sur votre appareil, et aucune facture de stockage qui grandit à chaque photo. Vos photos ne quittent jamais votre disque, sauf si vous choisissez de les partager." },
      ],
      closing: "Curieux ? <a href=\"pricing.html\">Voyez les formules</a> ou <a href=\"download.html\">téléchargez Siegu gratuitement</a>. Vous venez d'Apple Photos sur Mac ? <a href=\"guide-apple-photos.html\">Lisez le guide d'import Apple Photos</a>. Voyez aussi <a href=\"compare.html\">Siegu contre Google Photos</a>.",
    },
    es: {
      title: "Siegu contra Apple Photos, una fototeca privada sin nube y sin dependencia",
      description: "Apple Photos es genial si todos tus dispositivos son Apple. Siegu guarda tus fotos y la IA que las organiza en tu propio dispositivo, sin iCloud, sin factura de almacenamiento y sin dependencia de plataforma.",
      introTitle: "En resumen",
      introParas: [
        "Apple Photos viene en cada iPhone, iPad y Mac, y se sincroniza con iCloud Photos. Tus originales a resolución completa están en la nube, tus dispositivos guardan versiones más ligeras, y tienes 5 GB gratis, compartidos con copias de seguridad y archivos. Si vives por completo dentro de Apple, es difícil de superar.",
        "Siegu es para quienes quieren la misma biblioteca privada sin nube y sin dependencia. Tus fotos y la IA que las organiza funcionan en tu dispositivo, tu biblioteca vive en tu disco, y no hay una factura de almacenamiento que crece con cada foto. Funciona en Windows, Linux y Android. Una versión para Mac llegará pronto.",
      ],
      glanceTitle: "De un vistazo",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Dónde viven tus fotos", "En iCloud, la nube de Apple", "Solo en tu dispositivo"],
        ["Funciona en", "iPhone, iPad, Mac (completo); Windows (limitado); sin app para Android", "Windows, Linux, Android; Mac próximamente"],
        ["Almacenamiento gratis", "5 GB, compartidos con copias de seguridad y archivos", "Ilimitado, tu disco"],
        ["Factura de almacenamiento", "iCloud+ desde 0,99 $ al mes por 50 GB", "Ninguna, tu disco es el límite"],
        ["Agrupación por rostros y búsqueda inteligente", "Integrada en la app Fotos", "Integrada en Siegu, en tu dispositivo"],
        ["Exportación / dependencia", "Exportación desde iCloud o transferencia a Google Photos", "Los archivos se quedan en local"],
        ["Código abierto", "No", "Sí"],
        ["Funciona sin conexión", "Tu biblioteca en el dispositivo, sí", "Sí, la biblioteca está en tu dispositivo"],
      ],
      bulletsTitle: "Cuál te conviene",
      bullets: [
        { strong: "Elige Apple Photos si vives dentro de Apple.", text: "Todos tus dispositivos son iPhone, iPad o Mac, y pagas iCloud+ con gusto a medida que tu biblioteca crece. Ya está ahí, se sincroniza solo y simplemente funciona." },
        { strong: "Elige Siegu si no quieres nube ni dependencia.", text: "Tu biblioteca en tu propia máquina, búsqueda privada y agrupación por rostros en tu dispositivo, y ninguna factura de almacenamiento que crece con cada foto. Tus fotos nunca salen de tu disco a menos que elijas compartirlas." },
      ],
      closing: "¿Tienes curiosidad? <a href=\"pricing.html\">Mira los planes</a> o <a href=\"download.html\">descarga Siegu gratis</a>. ¿Vienes de Apple Photos en un Mac? <a href=\"guide-apple-photos.html\">Lee la guía de importación de Apple Photos</a>. Mira también <a href=\"compare.html\">Siegu contra Google Photos</a>.",
    },
    pap: {
      title: "Siegu kontra Apple Photos, un biblioteka privá sin cloud y sin lock-in",
      description: "Apple Photos ta ekselente si tur bo aparatonan ta di Apple. Siegu ta warda bo potrètnan y e AI ku ta organisá nan riba bo mes aparato, sin iCloud, sin kuenta di storage y sin lock-in di plataforma.",
      introTitle: "Den poko palabra",
      introParas: [
        "Apple Photos ta riba kada iPhone, iPad y Mac, y e ta sinkronisá ku iCloud Photos. Bo originalnan na resolushon kompletu ta den cloud, bo aparatonan ta warda vershonnan mas chikí, y bo ta haña 5 GB grátis, kompartí ku backup y file. Si bo ta biba kompletamente den Apple, e ta difísil pa super'é.",
        "Siegu ta pa hende ku ke e mesun biblioteka privá sin cloud y sin lock-in. Bo potrètnan y e AI ku ta organisá nan ta kore riba bo aparato, bo biblioteka ta biba riba bo disko, y no tin un kuenta di storage ku ta krese ku kada potrèt. E ta traha riba Windows, Linux y Android. Un vershon pa Mac ta biniendo pronto.",
      ],
      glanceTitle: "Na un bista",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Unda bo potrètnan ta biba", "Den iCloud, e cloud di Apple", "Solamente riba bo aparato"],
        ["E ta traha riba", "iPhone, iPad, Mac (kompletu); Windows (limitá); sin app pa Android", "Windows, Linux, Android; Mac ta biniendo pronto"],
        ["Storage grátis", "5 GB, kompartí ku backup y file", "Ilimitá, bo disko"],
        ["Kuenta di storage", "iCloud+ for di $0.99 pa luna pa 50 GB", "Niun, bo disko ta e límite"],
        ["Agrupashon di kara y buska inteligente", "Den e app Photos", "Den Siegu, riba bo aparato"],
        ["Eksport / lock-in", "Eksport for di iCloud òf transfer pa Google Photos", "File ta keda lokal"],
        ["Open source", "No", "Si"],
        ["E ta traha offline", "Bo biblioteka riba e aparato, si", "Si, e biblioteka ta riba bo aparato"],
      ],
      bulletsTitle: "Kua ta pas bo",
      bullets: [
        { strong: "Skohe Apple Photos si bo ta biba den Apple.", text: "Tur bo aparatonan ta iPhone, iPad òf Mac, y bo ta paga iCloud+ ku gustu mientras bo biblioteka ta krese. E ta einan kaba, e ta sinkronisá su mes, y e ta traha." },
        { strong: "Skohe Siegu si bo no ke cloud ni lock-in.", text: "Bo biblioteka riba bo mes mashin, buska privá y agrupashon di kara riba bo aparato, y niun kuenta di storage ku ta krese ku kada potrèt. Bo potrètnan nunka ta sali for di bo disko, a menos ku bo skohe pa kompartí nan." },
      ],
      closing: "Kurioso? <a href=\"pricing.html\">Wak e plannan</a> òf <a href=\"download.html\">download Siegu grátis</a>. Bo ta bini for di Apple Photos riba un Mac? <a href=\"guide-apple-photos.html\">Lesa e guia di importashon di Apple Photos</a>. Wak tambe <a href=\"compare.html\">Siegu kontra Google Photos</a>.",
    },
    de: {
      title: "Siegu gegen Apple Photos, eine private Fotobibliothek ohne Cloud und ohne Bindung",
      description: "Apple Photos ist großartig, wenn jedes Gerät, das du besitzt, von Apple ist. Siegu hält deine Fotos und die KI, die sie organisiert, auf deinem eigenen Gerät, ohne iCloud, ohne Speicherrechnung und ohne Bindung an eine Plattform.",
      introTitle: "Die Kurzversion",
      introParas: [
        "Apple Photos ist auf jedem iPhone, iPad und Mac, und synchronisiert über iCloud Photos. Deine Originale in voller Auflösung liegen in der Cloud, deine Geräte halten kleinere Versionen, und du bekommst 5 GB gratis, geteilt mit Backups und Dateien. Wenn du komplett in Apple lebst, ist es schwer zu schlagen.",
        "Siegu ist für Menschen, die dieselbe private Bibliothek ohne Cloud und ohne Bindung wollen. Deine Fotos und die KI, die sie organisiert, laufen auf deinem Gerät, deine Bibliothek liegt auf deiner Festplatte, und es gibt keine Speicherrechnung, die mit jedem Foto wächst. Läuft auf Windows, Linux und Android. Eine Mac-Version kommt bald.",
      ],
      glanceTitle: "Auf einen Blick",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Wo deine Fotos leben", "In iCloud, Apples Cloud", "Nur auf deinem Gerät"],
        ["Läuft auf", "iPhone, iPad, Mac (vollständig); Windows (eingeschränkt); keine Android-App", "Windows, Linux, Android; Mac kommt bald"],
        ["Kostenloser Speicher", "5 GB, geteilt mit Backups und Dateien", "Unbegrenzt, deine Festplatte"],
        ["Speicherrechnung", "iCloud+ ab 0,99 $ im Monat für 50 GB", "Keine, deine Festplatte ist die Grenze"],
        ["Gesichtsgruppierung und intelligente Suche", "In der Fotos-App eingebaut", "In Siegu eingebaut, auf deinem Gerät"],
        ["Export / Bindung", "Export aus iCloud oder Umzug zu Google Photos", "Dateien bleiben lokal"],
        ["Open Source", "Nein", "Ja"],
        ["Funktioniert offline", "Deine Bibliothek auf dem Gerät, ja", "Ja, die Bibliothek liegt auf deinem Gerät"],
      ],
      bulletsTitle: "Welcher passt zu dir",
      bullets: [
        { strong: "Nimm Apple Photos, wenn du in Apple lebst.", text: "Jedes Gerät, das du besitzt, ist ein iPhone, iPad oder Mac, und du zahlst gern iCloud+, während deine Bibliothek wächst. Es ist schon da, es synchronisiert sich selbst, und es funktioniert einfach." },
        { strong: "Nimm Siegu, wenn du keine Cloud und keine Bindung willst.", text: "Deine Bibliothek auf deinem eigenen Rechner, private Suche und Gesichtsgruppierung auf deinem Gerät, und keine Speicherrechnung, die mit jedem Foto wächst. Deine Fotos verlassen deine Festplatte nie, es sei denn, du entscheidest dich, sie zu teilen." },
      ],
      closing: "Neugierig? <a href=\"pricing.html\">Sieh dir die Tarife an</a> oder <a href=\"download.html\">lade Siegu kostenlos herunter</a>. Kommst du von Apple Photos auf einem Mac? <a href=\"guide-apple-photos.html\">Lies die Importanleitung für Apple Photos</a>. Sieh dir auch <a href=\"compare.html\">Siegu gegen Google Photos</a> an.",
    },
    it: {
      title: "Siegu contro Apple Photos, una fototeca privata senza cloud e senza vincoli",
      description: "Apple Photos è ottimo se tutti i dispositivi che possiedi sono Apple. Siegu tiene le tue foto e l'IA che le organizza sul tuo dispositivo, senza iCloud, senza bolletta di archiviazione e senza vincoli di piattaforma.",
      introTitle: "In breve",
      introParas: [
        "Apple Photos è su ogni iPhone, iPad e Mac, e si sincronizza con iCloud Photos. I tuoi originali a piena risoluzione sono nel cloud, i tuoi dispositivi tengono versioni più leggere, e hai 5 GB gratis, condivisi con backup e file. Se vivi completamente dentro Apple, è difficile da battere.",
        "Siegu è per chi vuole la stessa libreria privata senza cloud e senza vincoli. Le tue foto e l'IA che le organizza girano sul tuo dispositivo, la tua libreria vive sul tuo disco, e non c'è nessuna bolletta di archiviazione che cresce a ogni foto. Funziona su Windows, Linux e Android. Una versione per Mac sta arrivando.",
      ],
      glanceTitle: "In uno sguardo",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Dove vivono le tue foto", "Su iCloud, il cloud di Apple", "Solo sul tuo dispositivo"],
        ["Funziona su", "iPhone, iPad, Mac (completo); Windows (limitato); nessuna app Android", "Windows, Linux, Android; Mac in arrivo"],
        ["Spazio gratuito", "5 GB, condivisi con backup e file", "Illimitato, il tuo disco"],
        ["Bolletta di archiviazione", "iCloud+ da 0,99 $ al mese per 50 GB", "Nessuna, il tuo disco è il limite"],
        ["Raggruppamento volti e ricerca intelligente", "Integrato nell'app Foto", "Integrato in Siegu, sul tuo dispositivo"],
        ["Esportazione / vincolo", "Esportazione da iCloud o passaggio a Google Photos", "I file restano in locale"],
        ["Open source", "No", "Sì"],
        ["Funziona offline", "La tua libreria sul dispositivo, sì", "Sì, la libreria è sul tuo dispositivo"],
      ],
      bulletsTitle: "Quale fa per te",
      bullets: [
        { strong: "Scegli Apple Photos se vivi dentro Apple.", text: "Tutti i dispositivi che possiedi sono iPhone, iPad o Mac, e paghi volentieri iCloud+ mentre la tua libreria cresce. È già lì, si sincronizza da solo, e funziona e basta." },
        { strong: "Scegli Siegu se non vuoi cloud né vincoli.", text: "La tua libreria sulla tua macchina, ricerca privata e raggruppamento per volti sul tuo dispositivo, e nessuna bolletta di archiviazione che cresce a ogni foto. Le tue foto non lasciano mai il tuo disco, a meno che tu scelga di condividerle." },
      ],
      closing: "Curioso? <a href=\"pricing.html\">Guarda i piani</a> o <a href=\"download.html\">scarica Siegu gratis</a>. Vieni da Apple Photos su Mac? <a href=\"guide-apple-photos.html\">Leggi la guida all'importazione da Apple Photos</a>. Guarda anche <a href=\"compare.html\">Siegu contro Google Photos</a>.",
    },
    pt: {
      title: "Siegu contra o Apple Photos, uma fototeca privada sem nuvem e sem dependência",
      description: "O Apple Photos é ótimo se todos os teus dispositivos são Apple. O Siegu mantém as tuas fotos e a IA que as organiza no teu próprio dispositivo, sem iCloud, sem fatura de armazenamento e sem dependência de plataforma.",
      introTitle: "Em resumo",
      introParas: [
        "O Apple Photos está em cada iPhone, iPad e Mac, e sincroniza com o iCloud Photos. Os teus originais em resolução completa estão na nuvem, os teus dispositivos guardam versões mais leves, e tens 5 GB grátis, partilhados com cópias de segurança e ficheiros. Se vives por completo dentro da Apple, é difícil de bater.",
        "O Siegu é para quem quer a mesma biblioteca privada sem nuvem e sem dependência. As tuas fotos e a IA que as organiza correm no teu dispositivo, a tua biblioteca vive no teu disco, e não há uma fatura de armazenamento que cresce a cada foto. Funciona em Windows, Linux e Android. Uma versão para Mac está a caminho.",
      ],
      glanceTitle: "Num relance",
      tableHead: ["Apple Photos", "Siegu"],
      tableRows: [
        ["Onde vivem as tuas fotos", "No iCloud, a nuvem da Apple", "Só no teu dispositivo"],
        ["Funciona em", "iPhone, iPad, Mac (completo); Windows (limitado); sem app Android", "Windows, Linux, Android; Mac em breve"],
        ["Armazenamento grátis", "5 GB, partilhados com cópias de segurança e ficheiros", "Ilimitado, o teu disco"],
        ["Fatura de armazenamento", "iCloud+ desde 0,99 $ por mês por 50 GB", "Nenhuma, o teu disco é o limite"],
        ["Agrupamento de rostos e pesquisa inteligente", "Integrado na app Fotografias", "Integrado no Siegu, no teu dispositivo"],
        ["Exportação / dependência", "Exportação do iCloud ou mudança para o Google Photos", "Os ficheiros ficam em local"],
        ["Código aberto", "Não", "Sim"],
        ["Funciona offline", "A tua biblioteca no dispositivo, sim", "Sim, a biblioteca está no teu dispositivo"],
      ],
      bulletsTitle: "Qual é o certo para ti",
      bullets: [
        { strong: "Escolhe o Apple Photos se vives dentro da Apple.", text: "Todos os teus dispositivos são iPhone, iPad ou Mac, e pagas o iCloud+ com gosto à medida que a tua biblioteca cresce. Já está lá, sincroniza sozinho e simplesmente funciona." },
        { strong: "Escolhe o Siegu se não queres nuvem nem dependência.", text: "A tua biblioteca na tua própria máquina, pesquisa privada e agrupamento por rostos no teu dispositivo, e nenhuma fatura de armazenamento que cresce a cada foto. As tuas fotos nunca saem do teu disco, a menos que escolhas partilhá-las." },
      ],
      closing: "Curioso? <a href=\"pricing.html\">Vê os planos</a> ou <a href=\"download.html\">descarrega o Siegu grátis</a>. Vens do Apple Photos num Mac? <a href=\"guide-apple-photos.html\">Lê o guia de importação do Apple Photos</a>. Vê também <a href=\"compare.html\">Siegu contra o Google Photos</a>.",
    },
  },
  'google-photos-alternative.html': {
    en: {
      title: "Google Photos alternative: a private photo library with no cloud",
      description: "Looking for a Google Photos alternative? Siegu keeps your photos and the AI that organizes them on your own device. No 15 GB limit, no storage bill, no uploads. See why people leave and how to switch.",
      introTitle: "Why people leave Google Photos",
      introParas: [
        "Google Photos is a good product, and for years it felt free. Then the unlimited backup ended in June 2021, and every photo started counting against 15 GB shared with Gmail and Drive. When the 15 GB fills up, photos stop backing up, and even Gmail can be affected.",
        "The bill grows with your library: 100 GB is $1.99 a month, 2 TB is $9.99 a month, and the photos are processed in Google's cloud to power the search and grouping. Leaving means exporting everything with Google Takeout, and the dates do not always survive the trip.",
      ],
      leaveTitle: "What pushes people out",
      leaveItems: [
        { strong: "The 15 GB wall.", text: "15 GB sounds like a lot until it is shared with Gmail and Drive. One full inbox and your photos stop backing up." },
        { strong: "A bill that grows with every photo.", text: "100 GB is $1.99 a month, 2 TB is $9.99 a month. The more you shoot, the more you pay, every month, forever." },
        { strong: "Your photos processed in Google's cloud.", text: "The search, the face grouping, the memories, all of it runs on Google's servers, on photos you uploaded." },
        { strong: "Leaving is a project.", text: "Takeout exports your library into folders and JSON sidecars, and the dates sometimes come out wrong. You have to fix it yourself." },
      ],
      differentTitle: "What Siegu does differently",
      differentItems: [
        { strong: "No storage limit.", text: "Your disk is the limit. A lifetime of photos costs nothing extra, because there is no cloud to rent." },
        { strong: "No uploads, ever.", text: "Your photos and the AI that organizes them live on your device. Nothing is sent to a server to be processed." },
        { strong: "Search that runs on your machine.", text: "Ask in natural language, find a face, a place, a trip. On-device AI, computed on your hardware." },
        { strong: "Your files stay yours.", text: "Your library is a folder of files on your disk. There is no export step, no lock-in, nothing to take back." },
      ],
      ctaDownload: "Download Siegu free",
      ctaDemo: "Try the live demo",
      closing: "Ready to switch? <a href=\"guide-google-photos.html\">Follow the Google Photos import guide</a> and move your library with Takeout, or read the <a href=\"compare.html\">full Siegu vs Google Photos comparison</a>.",
    },
    nl: {
      title: "Google Photos alternatief: een private fotobibliotheek zonder cloud",
      description: "Op zoek naar een Google Photos alternatief? Siegu houdt je foto's en de AI die ze organiseert op je eigen apparaat. Geen limiet van 15 GB, geen opslagrekening, geen uploads. Zie waarom mensen vertrekken en hoe je overstapt.",
      introTitle: "Waarom mensen Google Photos verlaten",
      introParas: [
        "Google Photos is een goed product, en jarenlang voelde het gratis. Toen stopte de onbeperkte back-up in juni 2021, en elke foto ging meetellen voor 15 GB die je deelt met Gmail en Drive. Als die 15 GB vol zit, stoppen je foto's met back-uppen, en zelfs Gmail kan er last van krijgen.",
        "De rekening groeit met je bibliotheek: 100 GB is $1,99 per maand, 2 TB is $9,99 per maand, en de foto's worden verwerkt in de cloud van Google om de zoekfunctie en groepering aan te drijven. Vertrekken betekent alles exporteren met Google Takeout, en de datums overleven de reis niet altijd.",
      ],
      leaveTitle: "Wat mensen wegduwt",
      leaveItems: [
        { strong: "De muur van 15 GB.", text: "15 GB klinkt als veel tot je het deelt met Gmail en Drive. Eén volle inbox en je foto's stoppen met back-uppen." },
        { strong: "Een rekening die groeit met elke foto.", text: "100 GB is $1,99 per maand, 2 TB is $9,99 per maand. Hoe meer je fotografeert, hoe meer je betaalt, elke maand, voor altijd." },
        { strong: "Je foto's verwerkt in de cloud van Google.", text: "Het zoeken, de gezichtsgroepering, de herinneringen, het draait allemaal op de servers van Google, op foto's die je hebt geüpload." },
        { strong: "Vertrekken is een project.", text: "Takeout exporteert je bibliotheek naar mappen en JSON-sidecars, en de datums komen er soms verkeerd uit. Dat moet je zelf oplossen." },
      ],
      differentTitle: "Wat Siegu anders doet",
      differentItems: [
        { strong: "Geen opslaglimiet.", text: "Je schijf is de limiet. Een leven aan foto's kost niets extra, want er is geen cloud om te huren." },
        { strong: "Geen uploads, nooit.", text: "Je foto's en de AI die ze organiseert leven op je apparaat. Er wordt niets naar een server gestuurd om verwerkt te worden." },
        { strong: "Zoeken dat draait op je machine.", text: "Vraag in gewone taal, vind een gezicht, een plek, een reis. AI op je apparaat, berekend op je eigen hardware." },
        { strong: "Je bestanden blijven van jou.", text: "Je bibliotheek is een map met bestanden op je schijf. Er is geen exportstap, geen lock-in, niets om terug te halen." },
      ],
      ctaDownload: "Download Siegu gratis",
      ctaDemo: "Probeer de live demo",
      closing: "Klaar om over te stappen? <a href=\"guide-google-photos.html\">Volg de importhandleiding voor Google Photos</a> en verhuis je bibliotheek met Takeout, of lees de <a href=\"compare.html\">volledige vergelijking van Siegu met Google Photos</a>.",
    },
    fr: {
      title: "Alternative à Google Photos : une photothèque privée sans cloud",
      description: "Vous cherchez une alternative à Google Photos ? Siegu garde vos photos et l'IA qui les organise sur votre propre appareil. Pas de limite de 15 Go, pas de facture de stockage, pas de mise en ligne. Voyez pourquoi les gens partent et comment passer à Siegu.",
      introTitle: "Pourquoi les gens quittent Google Photos",
      introParas: [
        "Google Photos est un bon produit, et pendant des années il semblait gratuit. Puis la sauvegarde illimitée s'est arrêtée en juin 2021, et chaque photo a commencé à compter dans les 15 Go partagés avec Gmail et Drive. Quand ces 15 Go sont pleins, vos photos ne se sauvegardent plus, et même Gmail peut être affecté.",
        "La facture grandit avec votre bibliothèque : 100 Go coûtent 1,99 $ par mois, 2 To coûtent 9,99 $ par mois, et les photos sont traitées dans le cloud de Google pour faire tourner la recherche et le regroupement. Partir veut dire tout exporter avec Google Takeout, et les dates ne survivent pas toujours au voyage.",
      ],
      leaveTitle: "Ce qui pousse les gens dehors",
      leaveItems: [
        { strong: "Le mur des 15 Go.", text: "15 Go, ça semble beaucoup jusqu'à ce qu'on les partage avec Gmail et Drive. Une boîte mail pleine et vos photos ne se sauvegardent plus." },
        { strong: "Une facture qui grandit à chaque photo.", text: "100 Go coûtent 1,99 $ par mois, 2 To coûtent 9,99 $ par mois. Plus vous photographiez, plus vous payez, chaque mois, pour toujours." },
        { strong: "Vos photos traitées dans le cloud de Google.", text: "La recherche, le regroupement par visage, les souvenirs, tout tourne sur les serveurs de Google, sur des photos que vous avez mises en ligne." },
        { strong: "Partir est un projet.", text: "Takeout exporte votre bibliothèque en dossiers et fichiers JSON, et les dates en ressortent parfois fausses. C'est à vous de réparer." },
      ],
      differentTitle: "Ce que Siegu fait différemment",
      differentItems: [
        { strong: "Aucune limite de stockage.", text: "Votre disque est la limite. Une vie de photos ne coûte rien de plus, parce qu'il n'y a pas de cloud à louer." },
        { strong: "Aucune mise en ligne, jamais.", text: "Vos photos et l'IA qui les organise vivent sur votre appareil. Rien n'est envoyé à un serveur pour être traité." },
        { strong: "Une recherche qui tourne sur votre machine.", text: "Demandez en langage naturel, trouvez un visage, un lieu, un voyage. Une IA sur votre appareil, calculée sur votre matériel." },
        { strong: "Vos fichiers restent à vous.", text: "Votre bibliothèque est un dossier de fichiers sur votre disque. Pas d'étape d'export, pas de verrouillage, rien à récupérer." },
      ],
      ctaDownload: "Télécharger Siegu",
      ctaDemo: "Essayer la démo en direct",
      closing: "Prêt à passer à Siegu ? <a href=\"guide-google-photos.html\">Suivez le guide d'import Google Photos</a> et déplacez votre bibliothèque avec Takeout, ou lisez la <a href=\"compare.html\">comparaison complète entre Siegu et Google Photos</a>.",
    },
    es: {
      title: "Alternativa a Google Photos: una fototeca privada sin nube",
      description: "¿Buscas una alternativa a Google Photos? Siegu guarda tus fotos y la IA que las organiza en tu propio dispositivo. Sin límite de 15 GB, sin factura de almacenamiento, sin subidas. Mira por qué se va la gente y cómo cambiar.",
      introTitle: "Por qué la gente deja Google Photos",
      introParas: [
        "Google Photos es un buen producto, y durante años parecía gratis. Luego terminó la copia de seguridad ilimitada en junio de 2021, y cada foto empezó a contar dentro de los 15 GB compartidos con Gmail y Drive. Cuando esos 15 GB se llenan, tus fotos dejan de guardarse, e incluso Gmail puede verse afectado.",
        "La factura crece con tu biblioteca: 100 GB cuestan 1,99 $ al mes, 2 TB cuestan 9,99 $ al mes, y las fotos se procesan en la nube de Google para que funcionen la búsqueda y la agrupación. Irse significa exportar todo con Google Takeout, y las fechas no siempre sobreviven al viaje.",
      ],
      leaveTitle: "Lo que empuja a la gente fuera",
      leaveItems: [
        { strong: "El muro de los 15 GB.", text: "15 GB suena a mucho hasta que lo compartes con Gmail y Drive. Una bandeja de entrada llena y tus fotos dejan de guardarse." },
        { strong: "Una factura que crece con cada foto.", text: "100 GB cuestan 1,99 $ al mes, 2 TB cuestan 9,99 $ al mes. Cuanto más fotografías, más pagas, cada mes, para siempre." },
        { strong: "Tus fotos procesadas en la nube de Google.", text: "La búsqueda, la agrupación por rostros, los recuerdos, todo funciona en los servidores de Google, con fotos que subiste." },
        { strong: "Irse es un proyecto.", text: "Takeout exporta tu biblioteca en carpetas y archivos JSON, y las fechas a veces salen mal. Tienes que arreglarlo tú mismo." },
      ],
      differentTitle: "Lo que Siegu hace diferente",
      differentItems: [
        { strong: "Sin límite de almacenamiento.", text: "Tu disco es el límite. Toda una vida de fotos no cuesta nada extra, porque no hay nube que alquilar." },
        { strong: "Sin subidas, nunca.", text: "Tus fotos y la IA que las organiza viven en tu dispositivo. Nada se envía a un servidor para procesarlo." },
        { strong: "Una búsqueda que funciona en tu máquina.", text: "Pregunta en lenguaje natural, encuentra una cara, un lugar, un viaje. IA en tu dispositivo, calculada en tu hardware." },
        { strong: "Tus archivos siguen siendo tuyos.", text: "Tu biblioteca es una carpeta de archivos en tu disco. No hay paso de exportación, no hay dependencia, nada que recuperar." },
      ],
      ctaDownload: "Descargar Siegu",
      ctaDemo: "Probar la demo en vivo",
      closing: "¿Listo para cambiar? <a href=\"guide-google-photos.html\">Sigue la guía de importación de Google Photos</a> y mueve tu biblioteca con Takeout, o lee la <a href=\"compare.html\">comparación completa de Siegu con Google Photos</a>.",
    },
    pap: {
      title: "Alternativa pa Google Photos: un biblioteka privá sin cloud",
      description: "Bo ta buska un alternativa pa Google Photos? Siegu ta warda bo potrètnan y e AI ku ta organisá nan riba bo mes aparato. Sin límite di 15 GB, sin kuenta di storage, sin upload. Wak dikon hende ta bai y kon pa kambia.",
      introTitle: "Dikon hende ta laga Google Photos",
      introParas: [
        "Google Photos ta un bon produkto, y pa aña largu e tabata parse grátis. Despues e backup ilimitá a kaba na yüni 2021, y kada potrèt a kuminsá konta den e 15 GB kompartí ku Gmail y Drive. Ora e 15 GB ta yen, bo potrètnan ta stop di backup, y asta Gmail por wòrdu afektá.",
        "E kuenta ta krese ku bo biblioteka: 100 GB ta $1.99 pa luna, 2 TB ta $9.99 pa luna, y e potrètnan ta wòrdu prosesá den cloud di Google pa buska y agrupashon traha. Bai for di einan ta nifiká eksportá tur kos ku Google Takeout, y e fechanan no semper ta sobrebibí e biahe.",
      ],
      leaveTitle: "Kiko ta push hende afó",
      leaveItems: [
        { strong: "E muraya di 15 GB.", text: "15 GB ta parse hopi te ora bo ta komparti'é ku Gmail y Drive. Un inbox yen y bo potrètnan ta stop di backup." },
        { strong: "Un kuenta ku ta krese ku kada potrèt.", text: "100 GB ta $1.99 pa luna, 2 TB ta $9.99 pa luna. Mas bo ta saka potrèt, mas bo ta paga, kada luna, pa semper." },
        { strong: "Bo potrètnan prosesá den cloud di Google.", text: "E buska, e agrupashon di kara, e rekuerdonan, tur kos ta kore riba server di Google, ku potrèt ku bo a upload." },
        { strong: "Bai for di einan ta un proyekto.", text: "Takeout ta eksportá bo biblioteka den folder y file JSON, y e fechanan tin biaha ta sali robes. Bo mester drech'é bo mes." },
      ],
      differentTitle: "Kiko Siegu ta hasi diferente",
      differentItems: [
        { strong: "Sin límite di storage.", text: "Bo disko ta e límite. Un bida di potrèt no ta kosta nada èkstra, pasobra no tin cloud pa hür." },
        { strong: "Sin upload, nunka.", text: "Bo potrètnan y e AI ku ta organisá nan ta biba riba bo aparato. Nada ta wòrdu mandá na un server pa wòrdu prosesá." },
        { strong: "Buska ku ta kore riba bo mashin.", text: "Puntra den lenga natural, haña un kara, un lugá, un biahe. AI riba bo aparato, kalkulá riba bo hardware." },
        { strong: "Bo file ta keda di bo.", text: "Bo biblioteka ta un folder ku file riba bo disko. No tin paso di eksport, no tin lock-in, nada pa tuma bèk." },
      ],
      ctaDownload: "Download Siegu grátis",
      ctaDemo: "Purba e live demo",
      closing: "Kla pa kambia? <a href=\"guide-google-photos.html\">Sigui e guia di importashon di Google Photos</a> y move bo biblioteka ku Takeout, òf lesa e <a href=\"compare.html\">komparashon kompletu di Siegu ku Google Photos</a>.",
    },
    de: {
      title: "Google Photos Alternative: eine private Fotobibliothek ohne Cloud",
      description: "Suchst du eine Google Photos Alternative? Siegu hält deine Fotos und die KI, die sie organisiert, auf deinem eigenen Gerät. Kein 15-GB-Limit, keine Speicherrechnung, keine Uploads. Sieh, warum Menschen gehen und wie der Wechsel geht.",
      introTitle: "Warum Menschen Google Photos verlassen",
      introParas: [
        "Google Photos ist ein gutes Produkt, und jahrelang fühlte es sich kostenlos an. Dann endete das unbegrenzte Backup im Juni 2021, und jedes Foto zählte plötzlich zu den 15 GB, die du mit Gmail und Drive teilst. Wenn die 15 GB voll sind, hören deine Fotos auf zu sichern, und sogar Gmail kann darunter leiden.",
        "Die Rechnung wächst mit deiner Bibliothek: 100 GB kosten 1,99 $ im Monat, 2 TB kosten 9,99 $ im Monat, und die Fotos werden in Googles Cloud verarbeitet, damit Suche und Gruppierung funktionieren. Zu gehen heißt, alles mit Google Takeout zu exportieren, und die Daten überleben die Reise nicht immer.",
      ],
      leaveTitle: "Was Menschen raustreibt",
      leaveItems: [
        { strong: "Die 15-GB-Wand.", text: "15 GB klingen nach viel, bis du sie mit Gmail und Drive teilst. Ein voller Posteingang und deine Fotos hören auf zu sichern." },
        { strong: "Eine Rechnung, die mit jedem Foto wächst.", text: "100 GB kosten 1,99 $ im Monat, 2 TB kosten 9,99 $ im Monat. Je mehr du fotografierst, desto mehr zahlst du, jeden Monat, für immer." },
        { strong: "Deine Fotos in Googles Cloud verarbeitet.", text: "Die Suche, die Gesichtsgruppierung, die Erinnerungen, alles läuft auf Googles Servern, mit Fotos, die du hochgeladen hast." },
        { strong: "Zu gehen ist ein Projekt.", text: "Takeout exportiert deine Bibliothek in Ordner und JSON-Dateien, und die Daten kommen manchmal falsch heraus. Das musst du selbst reparieren." },
      ],
      differentTitle: "Was Siegu anders macht",
      differentItems: [
        { strong: "Kein Speicherlimit.", text: "Deine Festplatte ist die Grenze. Ein Leben an Fotos kostet nichts extra, weil es keine Cloud zu mieten gibt." },
        { strong: "Keine Uploads, nie.", text: "Deine Fotos und die KI, die sie organisiert, leben auf deinem Gerät. Nichts wird an einen Server geschickt, um verarbeitet zu werden." },
        { strong: "Suche, die auf deiner Maschine läuft.", text: "Frag in natürlicher Sprache, finde ein Gesicht, einen Ort, eine Reise. KI auf deinem Gerät, berechnet auf deiner Hardware." },
        { strong: "Deine Dateien bleiben deine.", text: "Deine Bibliothek ist ein Ordner mit Dateien auf deiner Festplatte. Kein Exportschritt, keine Bindung, nichts zurückzuholen." },
      ],
      ctaDownload: "Siegu herunterladen",
      ctaDemo: "Live-Demo ausprobieren",
      closing: "Bereit zu wechseln? <a href=\"guide-google-photos.html\">Folge der Importanleitung für Google Photos</a> und ziehe deine Bibliothek mit Takeout um, oder lies den <a href=\"compare.html\">vollständigen Vergleich von Siegu mit Google Photos</a>.",
    },
    it: {
      title: "Alternativa a Google Photos: una fototeca privata senza cloud",
      description: "Cerchi un'alternativa a Google Photos? Siegu tiene le tue foto e l'IA che le organizza sul tuo dispositivo. Nessun limite di 15 GB, nessuna bolletta di archiviazione, nessun caricamento. Vedi perché la gente se ne va e come passare.",
      introTitle: "Perché le persone lasciano Google Photos",
      introParas: [
        "Google Photos è un buon prodotto, e per anni sembrava gratis. Poi il backup illimitato è finito a giugno 2021, e ogni foto ha iniziato a contare nei 15 GB condivisi con Gmail e Drive. Quando quei 15 GB si riempiono, le tue foto smettono di fare backup, e persino Gmail può risentirne.",
        "La bolletta cresce con la tua libreria: 100 GB costano 1,99 $ al mese, 2 TB costano 9,99 $ al mese, e le foto vengono elaborate nel cloud di Google per far funzionare ricerca e raggruppamento. Andarsene vuol dire esportare tutto con Google Takeout, e le date non sempre sopravvivono al viaggio.",
      ],
      leaveTitle: "Cosa spinge la gente fuori",
      leaveItems: [
        { strong: "Il muro dei 15 GB.", text: "15 GB sembrano tanti finché non li condividi con Gmail e Drive. Una casella piena e le tue foto smettono di fare backup." },
        { strong: "Una bolletta che cresce a ogni foto.", text: "100 GB costano 1,99 $ al mese, 2 TB costano 9,99 $ al mese. Più scatti, più paghi, ogni mese, per sempre." },
        { strong: "Le tue foto elaborate nel cloud di Google.", text: "La ricerca, il raggruppamento per volti, i ricordi, tutto gira sui server di Google, con foto che hai caricato." },
        { strong: "Andarsene è un progetto.", text: "Takeout esporta la tua libreria in cartelle e file JSON, e le date a volte ne escono sbagliate. Devi sistemarle da solo." },
      ],
      differentTitle: "Cosa fa Siegu di diverso",
      differentItems: [
        { strong: "Nessun limite di archiviazione.", text: "Il tuo disco è il limite. Una vita di foto non costa nulla in più, perché non c'è nessun cloud da affittare." },
        { strong: "Nessun caricamento, mai.", text: "Le tue foto e l'IA che le organizza vivono sul tuo dispositivo. Niente viene inviato a un server per essere elaborato." },
        { strong: "Una ricerca che gira sulla tua macchina.", text: "Chiedi in linguaggio naturale, trova un volto, un luogo, un viaggio. IA sul tuo dispositivo, calcolata sul tuo hardware." },
        { strong: "I tuoi file restano tuoi.", text: "La tua libreria è una cartella di file sul tuo disco. Nessun passaggio di esportazione, nessun vincolo, niente da riprendere." },
      ],
      ctaDownload: "Scarica Siegu",
      ctaDemo: "Prova la demo dal vivo",
      closing: "Pronto a cambiare? <a href=\"guide-google-photos.html\">Segui la guida all'importazione da Google Photos</a> e sposta la tua libreria con Takeout, oppure leggi il <a href=\"compare.html\">confronto completo tra Siegu e Google Photos</a>.",
    },
    pt: {
      title: "Alternativa ao Google Photos: uma fototeca privada sem nuvem",
      description: "Procuras uma alternativa ao Google Photos? O Siegu mantém as tuas fotos e a IA que as organiza no teu próprio dispositivo. Sem limite de 15 GB, sem fatura de armazenamento, sem carregamentos. Vê porque é que as pessoas saem e como mudar.",
      introTitle: "Porque é que as pessoas deixam o Google Photos",
      introParas: [
        "O Google Photos é um bom produto, e durante anos parecia grátis. Depois a cópia de segurança ilimitada acabou em junho de 2021, e cada foto começou a contar nos 15 GB partilhados com o Gmail e o Drive. Quando esses 15 GB ficam cheios, as tuas fotos deixam de fazer cópia de segurança, e até o Gmail pode ser afetado.",
        "A fatura cresce com a tua biblioteca: 100 GB custam 1,99 $ por mês, 2 TB custam 9,99 $ por mês, e as fotos são processadas na nuvem da Google para a pesquisa e o agrupamento funcionarem. Sair significa exportar tudo com o Google Takeout, e as datas nem sempre sobrevivem à viagem.",
      ],
      leaveTitle: "O que empurra as pessoas para fora",
      leaveItems: [
        { strong: "O muro dos 15 GB.", text: "15 GB parecem muito até os partilhares com o Gmail e o Drive. Uma caixa de entrada cheia e as tuas fotos deixam de fazer cópia de segurança." },
        { strong: "Uma fatura que cresce com cada foto.", text: "100 GB custam 1,99 $ por mês, 2 TB custam 9,99 $ por mês. Quanto mais fotografas, mais pagas, todos os meses, para sempre." },
        { strong: "As tuas fotos processadas na nuvem da Google.", text: "A pesquisa, o agrupamento por rostos, as memórias, tudo corre nos servidores da Google, com fotos que carregaste." },
        { strong: "Sair é um projeto.", text: "O Takeout exporta a tua biblioteca em pastas e ficheiros JSON, e as datas por vezes saem erradas. Tens de as corrigir tu mesmo." },
      ],
      differentTitle: "O que o Siegu faz de diferente",
      differentItems: [
        { strong: "Sem limite de armazenamento.", text: "O teu disco é o limite. Uma vida de fotos não custa nada a mais, porque não há nuvem para alugar." },
        { strong: "Sem carregamentos, nunca.", text: "As tuas fotos e a IA que as organiza vivem no teu dispositivo. Nada é enviado para um servidor para ser processado." },
        { strong: "Uma pesquisa que corre na tua máquina.", text: "Pergunta em linguagem natural, encontra um rosto, um lugar, uma viagem. IA no teu dispositivo, calculada no teu hardware." },
        { strong: "Os teus ficheiros continuam a ser teus.", text: "A tua biblioteca é uma pasta de ficheiros no teu disco. Sem passo de exportação, sem dependência, nada para recuperar." },
      ],
      ctaDownload: "Descarregar o Siegu",
      ctaDemo: "Experimentar a demo ao vivo",
      closing: "Pronto para mudar? <a href=\"guide-google-photos.html\">Segue o guia de importação do Google Photos</a> e move a tua biblioteca com o Takeout, ou lê a <a href=\"compare.html\">comparação completa do Siegu com o Google Photos</a>.",
    },
  },
};
