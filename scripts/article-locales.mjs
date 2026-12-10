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
        ['Werbung / Datenabbau', 'Ja', 'Nie'],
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
        { h: '1. Exportez votre bibliothèque', paras: ['Allez sur <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, désélectionnez tous les produits, puis re-sélectionnez <strong>Google Photos</strong>. Choisissez une taille d\u2019archive adaptée à votre connexion, puis exportez.'] },
        { h: '2. Téléchargez et extrayez', paras: ['Google vous envoie une ou plusieurs archives (ZIP ou TGZ) par e-mail. Téléchargez-les toutes et extrayez-les dans un dossier sur la machine où Siegu est installé.'] },
        { h: '3. Installez Siegu', paras: ['Téléchargez l\u2019application gratuite Siegu pour Windows ou Linux. Elle fonctionne hors ligne et ne met jamais vos photos en ligne. Sur Mac ? Inscrivez-vous sur la liste d\u2019attente macOS et nous vous préviendrons dès son lancement.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Télécharger Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Essayer la démo en direct</a>'] },
        { h: '4. Importez le dossier extrait', paras: ['Dans Siegu, importez une bibliothèque existante et pointez vers le dossier Takeout extrait. Takeout conserve vos médias dans des dossiers comme <code>Photos from 2020</code> et un dossier <code>Albums</code>. Vous pouvez importer tout l\u2019extrait ou des dossiers individuels.'] },
        { h: '5. Laissez l\u2019IA sur votre appareil faire le reste', paras: ['Siegu déduplique, organise et indexe vos photos pour la recherche IA, le tout sur votre appareil, même hors ligne. Une fois que tout est là et vérifié, vous pouvez supprimer les originaux du cloud dans Google Photos.'] },
      ],
      note: {
        strong: 'Importé depuis iCloud ?',
        text: 'Le même flux d\u2019import fonctionne : téléchargez votre bibliothèque iCloud, puis importez le dossier dans Siegu. Le traitement reste local et privé.',
      },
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
        { h: '1. Exporta tu biblioteca', paras: ['Ve a <a href="https://takeout.google.com" target="_blank" rel="noopener">takeout.google.com</a>, desmarca todos los productos y vuelve a marcar <strong>Google Photos</strong>. Elige un tamaño de archivo adecuado para tu conexión y exporta.'] },
        { h: '2. Descarga y extrae', paras: ['Google te envía uno o más archivos (ZIP o TGZ) por correo. Descárgalos todos y extráelos en una carpeta de la máquina donde está Siegu.'] },
        { h: '3. Instala Siegu', paras: ['Descarga la aplicación gratuita de Siegu para Windows o Linux. Funciona sin conexión y nunca sube tus fotos. ¿Usas Mac? Únete a la lista de espera de macOS y te avisaremos cuando se lance.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Descargar Siegu</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Probar la demo en vivo</a>'] },
        { h: '4. Importa la carpeta extraída', paras: ['En Siegu, importa una biblioteca existente y apunta a la carpeta Takeout extraída. Takeout guarda tus medios en carpetas como <code>Photos from 2020</code> y una carpeta <code>Albums</code>. Puedes importar todo el contenido o carpetas individuales.'] },
        { h: '5. Deja que la IA en tu dispositivo haga el resto', paras: ['Siegu elimina duplicados, organiza e indexa tus fotos para la búsqueda con IA, todo en tu dispositivo, incluso sin conexión. Una vez que todo esté dentro y revisado, puedes borrar los originales de la nube en Google Photos.'] },
      ],
      note: {
        strong: '¿Importado desde iCloud?',
        text: 'El mismo flujo de importación funciona: descarga tu biblioteca de iCloud y luego importa la carpeta en Siegu. El procesamiento sigue siendo local y privado.',
      },
      closing: 'Quédate con tus recuerdos y deja atrás la nube. Mira cómo el <a href="docs.html#security-privacy">modelo de seguridad</a> de Siegu mantiene todo en tu máquina, o lee la <a href="compare.html">comparación completa con Google Photos</a>. ¿Vienes de Apple Photos en un Mac? <a href="guide-google-photos.html">Lee la guía de importación de Apple Photos</a>.',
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
        { h: '3. Siegu installieren', paras: ['Hol dir die kostenlose Siegu-App für Windows oder Linux. Sie funktioniert offline und lädt deine Fotos nie hoch. Auf einem Mac? Trag dich in die macOS-Warteliste ein und wir mailen dir, sobald sie startet.', '<a class="btn btn-ink" href="download.html" data-track="cta_get_started">Siegu herunterladen</a> <a class="btn btn-ghost" href="https://siegu.onrender.com" target="_blank" rel="noopener" data-track="demo_clicked">Live-Demo ausprobieren</a>'] },
        { h: '4. Den entpackten Ordner importieren', paras: ['Importiere in Siegu eine vorhandene Bibliothek und zeige auf den entpackten Takeout-Ordner. Takeout legt deine Medien in Ordnern wie <code>Photos from 2020</code> und einem Ordner <code>Albums</code> ab. Du kannst den gesamten Export oder einzelne Ordner importieren.'] },
        { h: '5. Die KI auf deinem Gerät den Rest machen lassen', paras: ['Siegu entfernt Duplikate, organisiert und indexiert deine Fotos für die KI-Suche, alles auf deinem Gerät, sogar offline. Wenn alles drin ist und du es geprüft hast, kannst du die Cloud-Originale in Google Photos löschen.'] },
      ],
      note: {
        strong: 'Aus iCloud importiert?',
        text: 'Derselbe Import funktioniert auch: Lade deine iCloud-Bibliothek herunter und importiere dann den Ordner in Siegu. Die Verarbeitung bleibt lokal und privat.',
      },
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
        { h: '1. Erst die Originale auf deinen Mac holen', paras: ['Wenn du iCloud-Fotos nutzt, prüfe zuerst Fotos &gt; Einstellungen &gt; iCloud. Wähle <strong>Originale auf diesen Mac laden</strong> und warte, bis die Synchronisierung fertig ist. Bei aktiviertem <strong>Mac-Speicher optimieren</strong> liegen manche deiner Originale in voller Größe nur in iCloud, nicht auf deinem Mac, und ein Export würde sie verpassen. Bei einer großen Bibliothek kann das über Nacht dauern, und du brauchst genug freien Speicherplatz, um sie zu halten.'] },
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
};
