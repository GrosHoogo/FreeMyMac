// Affiche un texte traduit qui contient des passages en <b>…</b>.

export function Rich({ text, bold = 'text-white' }: { text: string; bold?: string }) {
  const parts = text.split(/<b>(.*?)<\/b>/g)
  return (
    <>
      {parts.map((p, i) =>
        i % 2 ? (
          <b key={i} className={bold}>
            {p}
          </b>
        ) : (
          p
        ),
      )}
    </>
  )
}
