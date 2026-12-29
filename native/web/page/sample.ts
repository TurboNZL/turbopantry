// A made-up house: things, a few shops already walked, a list and some recipes.
type Api = (method: string, path: string, body?: unknown) => Promise<any>;
const day = (n: number) => new Date(Date.now() - n * 86_400_000).toISOString();

const RECIPES = [
  { title: 'Tomato pasta', servings: 4, totalMinutes: 25, ingredients: ['400 g spaghetti', '2 cans chopped tomatoes', '2 cloves garlic', '1 onion', '2 tbsp olive oil', 'Parmesan to serve'], steps: ['Chop the onion and garlic.', 'Soften them in the oil for 5 minutes.', 'Add the tomatoes and simmer for 15 minutes.', 'Cook the spaghetti for 10 minutes, then toss with the sauce.'] },
  { title: 'Fried rice', servings: 2, totalMinutes: 20, ingredients: ['2 cups cooked rice', '2 eggs', '1 cup frozen peas', '2 tbsp soy sauce', '1 onion', '1 tbsp oil'], steps: ['Fry the onion in the oil for 4 minutes.', 'Push it aside and scramble the eggs.', 'Add the rice, peas and soy sauce and fry for 5 minutes.'] },
  { title: 'Pancakes', servings: 4, totalMinutes: 20, ingredients: ['200 g flour', '2 eggs', '300 ml milk', '1 tbsp sugar', '30 g butter'], steps: ['Whisk the flour, sugar, eggs and milk.', 'Rest the batter for 10 minutes.', 'Cook in a little butter, 1 minute on each side.'] },
  { title: 'Chicken tray bake', servings: 4, totalMinutes: 50, ingredients: ['8 chicken drumsticks', '600 g potatoes', '2 carrots', '2 tbsp olive oil', '1 lemon'], steps: ['Heat the oven to 200 C.', 'Toss everything with the oil and lemon in a roasting dish.', 'Roast for 40 minutes.'] },
];
// name, and how many days ago it was bought each time
const BOUGHT: [string, number[]][] = [['Milk', [29, 22, 15, 8]], ['Bread', [22, 15, 8, 4]], ['Eggs', [29, 15, 2]], ['Butter', [29, 2]], ['Flour', [29]], ['Sugar', [29]], ['Spaghetti', [15]], ['Rice', [15]], ['Onions', [22, 8]], ['Carrots', [8]], ['Potatoes', [8]], ['Bananas', [22, 15, 8]], ['Cheese', [29, 15]], ['Olive oil', [29]], ['Soy sauce', [29]], ['Frozen peas', [15]], ['Chopped tomatoes', [15]], ['Garlic', [22]], ['Coffee', [29, 8]], ['Toilet paper', [22]]];
const LIST = ['Milk', 'Bananas', 'Bread', 'Yoghurt', 'Apples', 'Chicken drumsticks', 'Lemons', 'Dishwashing liquid', 'Parmesan', 'Coffee'];

export async function sample(api: Api) {
  const days = [...new Set(BOUGHT.flatMap((b) => b[1]))].sort((a, b) => b - a);
  for (const d of days) {
    const { added } = await api('POST', '/api/list/many', { lines: BOUGHT.filter((b) => b[1].includes(d)).map(([name]) => ({ name })) });
    await api('POST', '/api/trips', { id: `sample-trip-${d}`, at: day(d), storeId: null, ticks: added.map((a: any, i: number) => ({ entryId: a.entry.id, group: a.entry.category, at: new Date(Date.now() - d * 86_400_000 + i * 60_000).toISOString() })) });
  }
  for (const r of RECIPES) await api('POST', '/api/recipes', { ...r, ingredients: r.ingredients.map((raw) => { const m = /^([\d.]+)?\s*(g|ml|cups?|tbsp|cans?|cloves?)?\s*(.*?)( to serve)?$/.exec(raw)!; return { raw, quantity: m[1] ? Number(m[1]) : null, unit: m[2] ?? null, name: m[3], note: m[4]?.trim() ?? null }; }) });
  for (const name of LIST) await api('POST', '/api/list', { name, qty: null });
}
