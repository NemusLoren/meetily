import { t } from '@/i18n';

export interface ClinicalApproach {
  id: string;
  group: 'approach' | 'format';
  name: string;
  description: string;
  /** Istruzioni per l'AI, in italiano. Modificabili dalle impostazioni. */
  prompt: string;
}

const PREFS_FILE = 'preferences.json';
const KEY_DEFAULT = 'clinical_approach';
const KEY_ASKED = 'clinical_approach_asked';
const KEY_CUSTOM = 'clinical_approach_prompts';
/** Valore per "nessun orientamento in particolare". */
export const NO_APPROACH = 'none';

/** Regole comuni, aggiunte sempre quando c'è un orientamento attivo. Non modificabili. */
export const COMMON_RULES =
  "REGOLE GENERALI PER QUESTO ORIENTAMENTO: Usa solo ciò che è stato effettivamente detto in seduta; non inventare né dedurre fatti, nomi, date o diagnosi e non fare diagnosi. Usa il linguaggio dell'orientamento solo per organizzare ciò che è stato detto, mai per imporre interpretazioni che il testo non sostiene. Se qualcosa su cui l'orientamento si concentra non è stato discusso, omettilo invece di ipotizzarlo. Dove il modello di riassunto scelto ha già sezioni corrispondenti, riempile con questo taglio; altrimenti inserisci i punti nella sezione più vicina. Se la persona menziona autolesionismo, pensieri suicidari, violenza, abuso o qualsiasi altro rischio, riportalo in modo fedele e neutro, con le sue parole, in una breve sezione «Sicurezza e rischio»; non inventarlo mai e non minimizzarlo. Il testo è una bozza che il clinico rivedrà.";

function catalog(): ClinicalApproach[] {
  return [
    {
      id: 'cbt', group: 'approach', name: t("Cognitive-behavioural (CBT)"),
      description: t("Thoughts, emotions, behaviours, homework and measurable progress."),
      prompt: "ORIENTAMENTO CLINICO: terapia cognitivo-comportamentale (CBT). Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: l'agenda e il problema affrontato; le situazioni, i pensieri automatici, le emozioni e i comportamenti (la catena cognitivo-comportamentale); le credenze e le distorsioni cognitive emerse; la revisione dei compiti a casa precedenti e com'è andata; le tecniche usate in seduta (ristrutturazione cognitiva, esposizione, attivazione comportamentale, problem solving); i nuovi compiti concordati; eventuali punteggi o misure citati e come sono cambiati. Stile: concreto, strutturato, orientato agli obiettivi e ai progressi.",
    },
    {
      id: 'psychodynamic', group: 'approach', name: t("Psychodynamic / psychoanalytic"),
      description: t("Recurring themes, defences, transference, associations and dreams."),
      prompt: "ORIENTAMENTO CLINICO: psicodinamico / psicoanalitico. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: il materiale portato (libere associazioni, sogni, ricordi, lapsus); i temi e i conflitti ricorrenti; i meccanismi di difesa comparsi; il modello relazionale e, se il clinico lo menziona, transfert e controtransfert; gli interventi e le interpretazioni del clinico e come sono stati accolti; i collegamenti con il passato o con le sedute precedenti; le ipotesi da tenere presenti per la seduta successiva. Stile: riflessivo, prudente sul significato («sembra», «potrebbe essere legato a»), attento a ciò che non viene detto.",
    },
    {
      id: 'systemic', group: 'approach', name: t("Systemic-relational"),
      description: t("Relationships, family patterns, role of the symptom in the system."),
      prompt: "ORIENTAMENTO CLINICO: terapia sistemico-relazionale. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: le persone e le relazioni citate (una piccola mappa di chi è chi); gli schemi, le regole, i ruoli e i miti familiari e relazionali; la possibile funzione del sintomo nel sistema; le sequenze circolari (chi fa cosa in risposta a chi); le eccezioni e le risorse del sistema; le ipotesi, le riformulazioni, le domande e le prescrizioni del clinico. Stile: relazionale, non attribuisce colpe ai singoli, preferisce spiegazioni circolari a quelle lineari.",
    },
    {
      id: 'humanistic', group: 'approach', name: t("Humanistic / person-centred"),
      description: t("Lived experience, needs, resources and the therapeutic relationship."),
      prompt: "ORIENTAMENTO CLINICO: umanistico / centrato sulla persona (Rogers). Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: il vissuto della persona con le sue parole; i sentimenti e i bisogni espressi; i valori e il senso di sé, e ogni cambiamento nel modo di vedersi; le risorse, i punti di forza e i momenti di crescita; la qualità della relazione terapeutica (accettazione, empatia, congruenza); ciò che la persona vuole esplorare dopo. Stile: caldo, non direttivo, rispettoso delle parole della persona; evita etichette e interpretazioni da esperti.",
    },
    {
      id: 'gestalt', group: 'approach', name: t("Gestalt"),
      description: t("Here-and-now, contact, awareness and experiments."),
      prompt: "ORIENTAMENTO CLINICO: terapia della Gestalt. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: la figura emersa (ciò che spiccava nel campo); i bisogni e le situazioni incompiute; come è stato vissuto il contatto con sé, con gli altri e con l'ambiente, e le interruzioni di contatto (confluenza, introiezione, proiezione, retroflessione, deflessione); le sensazioni corporee e la consapevolezza nel «qui e ora»; gli esperimenti o le tecniche proposti (sedia vuota, dialogo, drammatizzazione) e ciò che ne è emerso; di che cosa la persona è diventata consapevole. Stile: fenomenologico, centrato sul presente, descrive l'esperienza invece di spiegarla.",
    },
    {
      id: 'emdr', group: 'approach', name: t("EMDR / trauma-focused"),
      description: t("Targets, protocol phases, body reactions, resources and closure."),
      prompt: "ORIENTAMENTO CLINICO: EMDR e lavoro sul trauma. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: la fase del protocollo (anamnesi, preparazione, valutazione, desensibilizzazione, installazione, scansione corporea, chiusura, rivalutazione); il ricordo o il target lavorato, con immagine, cognizione negativa e positiva; le emozioni e le sensazioni corporee; i livelli di disturbo e di validità (SUD / VOC) se citati e come sono cambiati; le risorse e gli esercizi di stabilizzazione usati; come è stata chiusa la seduta e lo stato della persona alla fine; le reazioni tra una seduta e l'altra e le indicazioni date. Stile: preciso e sobrio; non riportare dettagli crudi del trauma oltre quanto serve clinicamente.",
    },
    {
      id: 'act', group: 'approach', name: t("ACT (Acceptance and Commitment)"),
      description: t("Values, acceptance, defusion and committed action."),
      prompt: "ORIENTAMENTO CLINICO: ACT (Terapia di Accettazione e Impegno). Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: i valori espressi dalla persona; l'evitamento esperienziale e il suo costo; la fusione cognitiva e gli esercizi di defusione usati; l'accettazione e la disponibilità; il contatto con il momento presente; il sé come contesto; le azioni impegnate scelte o provate e gli ostacoli incontrati. Stile: pratico e guidato dai valori, riprende le metafore della persona.",
    },
    {
      id: 'dbt', group: 'approach', name: t("DBT (Dialectical Behaviour Therapy)"),
      description: t("Emotion regulation, target behaviours, skills and chain analysis."),
      prompt: "ORIENTAMENTO CLINICO: DBT (Terapia dialettico-comportamentale). Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: la scheda diario e i comportamenti bersaglio dall'ultima seduta (impulsi, azioni, intensità); l'analisi a catena del comportamento problema (vulnerabilità, evento scatenante, anelli, conseguenze); le abilità usate o insegnate (mindfulness, tolleranza del disagio, regolazione emotiva, efficacia interpersonale); le strategie di validazione e di cambiamento usate dal clinico; gli impegni presi e ciò che va esercitato. Stile: concreto, non giudicante, bilancia accettazione e cambiamento.",
    },
    {
      id: 'schema', group: 'approach', name: t("Schema Therapy"),
      description: t("Schemas, modes, unmet needs and limited reparenting."),
      prompt: "ORIENTAMENTO CLINICO: Schema Therapy. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: gli schemi maladattivi precoci e le modalità (bambino, coping, critico, adulto sano) attivati; i bisogni emotivi di base non soddisfatti e le esperienze precoci collegate; i fattori scatenanti nella vita attuale; le tecniche usate (rescripting con immagini, lavoro con le sedie, rigenitorialità limitata, flashcard) e la risposta; il rafforzamento dell'adulto sano; i prossimi passi. Stile: compassionevole, collega le reazioni presenti alle origini senza sovrainterpretare.",
    },
    {
      id: 'attachment', group: 'approach', name: t("Attachment and mentalization"),
      description: t("Attachment patterns, mental states of self and others, reflective capacity."),
      prompt: "ORIENTAMENTO CLINICO: lavoro orientato all'attaccamento e alla mentalizzazione. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: le relazioni e gli episodi descritti; il modello di attaccamento che suggeriscono (solo come lettura prudente); gli stati mentali attribuiti a sé e agli altri e quanto la persona riusciva a rifletterci (curiosità, certezza, «non sapere»); i momenti in cui la mentalizzazione si è persa o ritrovata; la regolazione emotiva e l'attivazione in seduta; gli interventi del clinico per ripristinare la riflessione; lo stato del legame terapeutico. Stile: curioso e prudente, centrato sugli stati mentali dietro i comportamenti.",
    },
    {
      id: 'brief', group: 'approach', name: t("Brief strategic / solution-focused"),
      description: t("Attempted solutions, exceptions, concrete goal, prescriptions."),
      prompt: "ORIENTAMENTO CLINICO: terapia breve strategica e orientata alle soluzioni. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: il problema descritto in termini concreti; le soluzioni già tentate e come mantengono il problema; l'obiettivo come lo dichiara la persona; le eccezioni, le risorse e ciò che già funziona; le domande di scala o del miracolo e le risposte; i miglioramenti dall'ultima seduta; le prescrizioni, i compiti o le riformulazioni date e com'è andata. Stile: breve, pragmatico, orientato all'azione, centrato su ciò che cambia.",
    },
    {
      id: 'couple_family', group: 'approach', name: t("Couple and family therapy"),
      description: t("Who attended, each person's position, interaction cycle and tasks."),
      prompt: "ORIENTAMENTO CLINICO: terapia di coppia e familiare. Scrivi gli appunti da questa prospettiva. Riporta, quando presenti: chi ha partecipato; la posizione, la richiesta e i sentimenti di ciascuno, riportati separatamente e con equità, senza schierarti; il ciclo di interazione che mantiene il problema; i momenti di vicinanza, riparazione o escalation durante la seduta; gli schemi di comunicazione e le regole non dette; gli interventi del clinico; gli accordi e i compiti tra una seduta e l'altra. Stile: equilibrato e imparziale, attribuisce ogni affermazione a chi l'ha detta.",
    },
    {
      id: 'assessment', group: 'format', name: t("Assessment / first interview"),
      description: t("Request, history, context, goals and hypotheses to verify."),
      prompt: "TIPO DI SEDUTA: valutazione o primo colloquio. Scrivi gli appunti come sintesi di accoglienza. Riporta, quando presenti: chi è la persona e il contesto (solo ciò che è stato detto); il motivo della richiesta e come è iniziato; i sintomi e le difficoltà attuali e il loro impatto sulla vita quotidiana; la storia personale, familiare, scolastica o lavorativa rilevante; i trattamenti precedenti; le risorse e i sostegni; le aspettative e gli obiettivi del lavoro; eventuali elementi di rischio; le domande aperte e le ipotesi da verificare nelle sedute successive. Stile: fattuale e ordinato; distingui chiaramente ciò che la persona ha riferito dalle impressioni del clinico.",
    },
    {
      id: 'supervision', group: 'format', name: t("Supervision / peer consultation"),
      description: t("Case presented, question, reflections and practical indications."),
      prompt: "TIPO DI SEDUTA: supervisione o intervisione. Scrivi gli appunti sulla supervisione stessa, non sulla terapia del paziente. Riporta, quando presenti: il caso presentato, in termini minimi e non identificativi; la domanda portata dal clinico; le riflessioni principali, le letture alternative e i punti di vista emersi; le difficoltà del clinico (controtransfert, impasse, questioni etiche); le indicazioni concrete e le decisioni; che cosa riportare la volta successiva. Stile: sintetico, protegge l'identità del paziente, tiene al centro l'apprendimento del clinico.",
    },
    {
      id: 'third_party', group: 'format', name: t("Report for third parties"),
      description: t("Prudent, neutral summary for a doctor, school or service."),
      prompt: "TIPO DI SEDUTA: relazione da condividere con un terzo (medico, scuola, altro servizio). Scrivi una sintesi prudente e neutra, adatta a essere letta da chi è fuori dalla terapia. Includi solo ciò che è clinicamente rilevante per lo scopo della relazione; lascia fuori i dettagli intimi, i nomi di terzi e tutto ciò che non serve. Usa formule caute («riferisce», «descrive»), nessuna diagnosi o etichetta che il clinico non abbia espresso, nessuna speculazione. Mantieni il testo breve e ben organizzato. Ricorda che il clinico deve rivederlo e decidere che cosa condividere, con il consenso del paziente.",
    },
  ];
}

export const clinicalApproaches = catalog;

export function approachById(id: string | null | undefined): ClinicalApproach | undefined {
  return id ? catalog().find((a) => a.id === id) : undefined;
}

async function store() {
  const { Store } = await import('@tauri-apps/plugin-store');
  return Store.load(PREFS_FILE);
}

/** Orientamento predefinito scelto nelle impostazioni generali: un identificatore, `none`, oppure null se mai scelto. */
export async function getDefaultApproach(): Promise<string | null> {
  try {
    return (await (await store()).get<string>(KEY_DEFAULT)) ?? null;
  } catch {
    return null;
  }
}

export async function setDefaultApproach(id: string): Promise<void> {
  const s = await store();
  await s.set(KEY_DEFAULT, id);
  await s.set(KEY_ASKED, true);
  await s.save();
}

/** true se la domanda del primo avvio è già stata fatta (o saltata). */
export async function wasApproachAsked(): Promise<boolean> {
  try {
    const s = await store();
    return !!(await s.get<boolean>(KEY_ASKED)) || (await s.get<string>(KEY_DEFAULT)) != null;
  } catch {
    return true;
  }
}

export async function markApproachAsked(): Promise<void> {
  try {
    const s = await store();
    await s.set(KEY_ASKED, true);
    await s.save();
  } catch {
    // la domanda potrebbe ripresentarsi al prossimo avvio
  }
}

/** Testi personalizzati dalle impostazioni, per identificatore. */
export async function getCustomPrompts(): Promise<Record<string, string>> {
  try {
    return (await (await store()).get<Record<string, string>>(KEY_CUSTOM)) ?? {};
  } catch {
    return {};
  }
}

/** Salva (o, con testo vuoto, ripristina) il testo personalizzato di un orientamento. */
export async function setCustomPrompt(id: string, text: string | null): Promise<void> {
  const s = await store();
  const all = { ...((await s.get<Record<string, string>>(KEY_CUSTOM)) ?? {}) };
  if (text && text.trim()) all[id] = text.trim();
  else delete all[id];
  await s.set(KEY_CUSTOM, all);
  await s.save();
}

/**
 * Il testo da dare all'AI per un paziente: `patientApproach` vuoto = predefinito generale, `none` = nessuno.
 * Restituisce stringa vuota se non c'è alcun orientamento.
 */
export async function approachInstructions(patientApproach: string | null | undefined): Promise<string> {
  const chosen = patientApproach || (await getDefaultApproach()) || NO_APPROACH;
  if (chosen === NO_APPROACH) return '';
  const approach = approachById(chosen);
  if (!approach) return '';
  const custom = (await getCustomPrompts())[chosen];
  return `${(custom && custom.trim()) || approach.prompt}\n\n${COMMON_RULES}`;
}
