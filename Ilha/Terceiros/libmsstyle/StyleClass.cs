// Parte do msstyleEditor (https://github.com/nptr/msstyleEditor), licença MIT — ver LICENSE-msstyleEditor.txt
#nullable disable
#pragma warning disable
using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Threading.Tasks;

namespace libmsstyle
{
    public class StyleClass
    {
        public int ClassId { get; set; }
        public string ClassName { get; set; }
        public Dictionary<int, StylePart> Parts { get; set; }

        public StyleClass()
        {
            Parts = new Dictionary<int, StylePart>();
        }
    }
}
