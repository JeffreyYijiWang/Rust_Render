// Shared by WGSL compute and the two hardware paths. Local +Z faces the viewer.
float pickf(bool ok,float a,float b){
 if(ok){return a;}
 return b;
}
float fifth(float c){
 float q=1.-clamp(c,0.,1.);
 return q*q*q*q*q;
}
float diel(float c,float eta){
 float t=1.-(1.-c*c)/(eta*eta);
 if(t<=0.){return 1.;}
 float ct=sqrt(t);
 float a=(c-eta*ct)/(c+eta*ct);
 float b=(eta*c-ct)/(eta*c+ct);
 return .5*(a*a+b*b);
}
mat3 axes(vec3 n,float degreesTurn){
 vec3 x=vec3(1.,0.,0.);
 if(abs(n.y)<.999){x=cross(vec3(0.,1.,0.),n);}
 x=normalize(x-n*dot(x,n));
 float a=degreesTurn*pi/180.;
 x=x*cos(a)+cross(n,x)*sin(a);
 return mat3(x,cross(n,x),n);
}
vec3 polar3(float z,float phi){
 float r=sqrt(max(0.,1.-z*z));
 return vec3(r*cos(phi),r*sin(phi),z);
}
// ax, ay, distribution (0 GGX, 1 Beckmann, 2 Blinn, 3 GTR1), exponent
vec4 shapeBR(Mat m,Mat b){
 float a=m.props.x*m.props.x;
 float k=sqrt(1.-.9*m.props.w);
 vec2 xy=max(vec2(.001),vec2(a/k,a*k));
 if(m.color.w==6.){
 float e=b.props.x;
 float t=sqrt(2./(e+2.));
 return vec4(t,t,2.,e);
 }
 return vec4(xy,b.odd.x,max(0.,2./(xy.x*xy.x)-2.));
}
vec4 coatBR(Mat b){
 float a=.1-.099*b.color.z;
 return vec4(a,a,3.,0.);
}
float distBR(vec4 a,vec3 h){
 float z=h.z*h.z;
 float area=a.x*a.y;
 vec2 s=h.xy/a.xy;
 float q=dot(s,s);
 if(a.z==3.){return (area-1.)/(pi*log(area)*(dot(h.xy,h.xy)+area*z));}
 if(a.z==2.){return (a.w+2.)*pow(max(h.z,0.),a.w)/(2.*pi);}
 if(a.z==1.){return exp(-q/max(z,1e-20))/(pi*area*max(z*z,1e-30));}
 return 1./(pi*area*(q+z)*(q+z));
}
float lamBR(vec4 a,vec3 v){
 float t=length(v.xy*a.xy)/max(abs(v.z),1e-15);
 if(a.z==1.){
 if(t<=.625){return 0.;}
 float k=1./t;
 return max(0.,(1.-1.259*k+.396*k*k)/(3.535*k+2.181*k*k));
 }
 return .5*(sqrt(1.+t*t)-1.);
}
float smithBR(vec4 a,vec3 v,vec3 l,bool corr){
 float x=lamBR(a,v);
 float y=lamBR(a,l);
 return 1./(1.+x+y+pickf(corr,0.,x*y));
}
float normalPdf(vec4 a,vec3 v,vec3 h,float strategy){
 if(strategy==0.&&a.z==0.){return distBR(a,h)*max(0.,dot(v,h))/(v.z*(1.+lamBR(a,v)));}
 return distBR(a,h)*h.z;
}
vec3 normalBR(vec4 a,vec3 v,float u,float phi,float strategy){
 if(a.z==2.){return polar3(pow(u,1./(a.w+2.)),phi);}
 if(a.z==3.){
 float k=a.x*a.x;
 return polar3(sqrt((1.-pow(k,u))/(1.-k)),phi);
 }
 vec3 scale=vec3(a.xy,1.);
 if(strategy==0.&&a.z==0.){
 vec3 vh=normalize(v*scale);
 vec3 t=vec3(1.,0.,0.);
 if(dot(vh.xy,vh.xy)>0.){t=normalize(vec3(-vh.y,vh.x,0.));}
 float x=sqrt(u)*cos(phi);
 float y=mix(sqrt(max(0.,1.-x*x)),sqrt(u)*sin(phi),.5*(1.+vh.z));
 return normalize(scale*(x*t+y*cross(vh,t)+sqrt(max(0.,1.-x*x-y*y))*vh));
 }
 float r=sqrt(pickf(a.z==1.,-log(1.-u),u/(1.-u)));
 return normalize(scale*vec3(r*cos(phi),r*sin(phi),1.));
}
float biggest(vec3 x){
 return max(x.x,max(x.y,x.z));
}
// First four proposal weights. The remaining mass belongs to diffuse transmission.
vec4 mixBR(Mat m,Mat b){
 if(m.color.w<=6.){
 float d=biggest(m.color.xyz)*b.dims.y;
 float s=biggest(m.odd.xyz)*b.dims.x;
 return vec4(d,s,0.,0.)/max(1e-20,d+s);
 }
 float t=(1.-m.props.z)*b.props.z;
 float d=(1.-m.props.z)*(1.-b.props.z);
 vec4 w=vec4(d*(1.-b.props.w),.25+.75*m.props.z,.25*b.color.y,t);
 return w/(dot(w,vec4(1.))+d*b.props.w);
}
bool mirrorBR(Mat m){
 return m.color.w==7.&&m.props.z==1.&&m.props.x==0.;
}
vec3 proposeBR(Mat m,Mat b,vec3 v,float eta){
 if(mirrorBR(m)){return vec3(-v.xy,v.z);}
 vec4 w=mixBR(m,b);
 float r=rnd();
 float u=rnd();
 float phi=2.*pi*rnd();
 bool back=r>=w.x+w.y+w.z;
 if(r<w.x||r>=dot(w,vec4(1.))||b.odd.y>=2.){
 return polar3(pickf(b.odd.y==2.,u,sqrt(u))*pickf(back,-1.,1.),phi);
 }
 if(m.color.w==5.){return axes(vec3(-v.xy,v.z),0.)*polar3(pow(u,1./(b.props.x+1.)),phi);}
 vec4 a=shapeBR(m,b);
 if(r>=w.x+w.y&&!back){a=coatBR(b);}
 vec3 h=normalBR(a,v,u,phi,b.odd.y);
 if(dot(v,h)<=0.){return vec3(0.);}
 vec3 l=reflect(-v,h);
 if(back){
 if(b.dims.z>0.){l.z=-l.z;}else{l=refract(-v,h,1./eta);}
 }
 if((l.z<0.)!=back){return vec3(0.);}
 return l;
}
// Return BSDF times absolute cosine, plus the full mixture density.
vec4 evalBR(Mat m,Mat b,vec3 v,vec3 l,float eta){
 if(v.z<=0.||l.z==0.||mirrorBR(m)){return vec4(0.);}
 vec4 w=mixBR(m,b);
 vec4 a=shapeBR(m,b);
 vec3 base=m.color.xyz;
 float metal=m.props.z;
 float nl=abs(l.z);
 float nv=v.z;
 float strat=b.odd.y;
 float dw=pickf(l.z>0.,w.x,max(0.,1.-dot(w,vec4(1.))));
 float sides=w.x+w.y+w.z;
 float prob=dw*nl/pi;
 if(strat>=2.){prob=pickf(l.z>0.,sides,1.-sides)*pickf(strat==2.,.5,nl)/pi;}
 if(l.z<0.){
 if(m.color.w!=9.){return vec4(0.);}
 vec3 trans=sqrt(base)*(1.-metal)*(1.-b.props.z)*b.props.w/pi;
 if(w.w<=0.){return vec4(trans*nl,prob);}
 bool thin=b.dims.z>0.;
 vec3 h=v+eta*l;
 if(thin){h=v+vec3(l.xy,nl);}
 if(dot(h,h)==0.){return vec4(trans*nl,prob);}
 h=normalize(h)*pickf(h.z<0.,-1.,1.);
 float vo=dot(v,h);
 float li=dot(l,h);
 if(vo<=0.||(!thin&&li>=0.)){return vec4(trans*nl,prob);}
 float den=vo+eta*li;
 float jac=pickf(thin,.25/vo,eta*eta*abs(li)/max(den*den,1e-25));
 float k=pickf(thin,.25,vo*jac/(eta*eta));
 trans+=sqrt(base)*(1.-metal)*b.props.z*(1.-diel(vo,eta))*distBR(a,h)*smithBR(a,v,l,true)*k/(nv*nl);
 if(strat<2.){prob+=w.w*normalPdf(a,v,h,strat)*jac;}
 return vec4(trans*nl,prob);
 }
 vec3 h=normalize(v+l);
 float vh=clamp(dot(v,h),1e-12,1.);
 bool classic=m.dims.w==0.;
 vec3 spec=m.odd.xyz*b.dims.x;
 if(m.color.w==5.){
 float phong=pow(max(0.,dot(vec3(-v.xy,nv),l)),b.props.x);
 if(strat<2.){prob+=w.y*(b.props.x+1.)*phong/(2.*pi);}
 return vec4(base*b.dims.y*nl*pickf(classic,1.,1./pi)+spec*phong*pickf(classic,1.,nl*(b.props.x+2.)/(2.*pi)),prob);
 }
 vec4 coat=coatBR(b);
 if(strat<2.){prob+=(w.y*normalPdf(a,v,h,strat)+w.z*normalPdf(coat,v,h,strat))/(4.*vh);}
 if(classic){return vec4(base*b.dims.y*nl+spec*pow(h.z,b.props.x),prob);}
 float lum=dot(base,vec3(.3,.6,.1));
 vec3 tint=vec3(1.);
 if(lum>0.){tint=base/lum;}
 vec3 f0=m.odd.xyz;
 if(m.color.w==6.){f0=spec;}
 if(m.color.w==8.){f0=.08*f0*mix(vec3(1.),tint,m.dims.x);}
 vec3 fr=mix(f0,vec3(1.),fifth(vh));
 if(b.odd.w>0.||m.color.w==9.){fr=vec3(diel(vh,eta));}
 fr=mix(fr,mix(base,vec3(1.),fifth(vh)),metal);
 float g=smithBR(a,v,l,b.odd.z>0.);
 if(m.color.w==8.){
 g=smithBR(a,v,l,false);
 if(b.odd.z==2.){
 float ag=.5+.5*m.props.x;
 g=smithBR(vec4(ag*ag,ag*ag,0.,0.),v,l,false);
 }
 }
 vec3 sumBR=fr*(distBR(a,h)*g/(4.*nv*nl));
 float fl=fifth(nl);
 float fv=fifth(nv);
 if(m.color.w<=7.){
 vec3 loss=(vec3(1.)-f0)*(vec3(1.)-f0)*(1.-fl)*(1.-fv);
 if(b.odd.w>0.){loss=vec3((1.-diel(nl,eta))*(1.-diel(nv,eta)));}
 sumBR+=base*b.dims.y*(1.-metal)*loss/pi;
 }else{
 float retro=m.props.x*vh*vh;
 float x=2.*retro-.5;
 float fd=(1.+x*fl)*(1.+x*fv);
 float ss=1.25*((1.+(retro-1.)*fl)*(1.+(retro-1.)*fv)*(1./(nl+nv)-.5)+.5);
 float k=(1.-metal)*(1.-b.props.z);
 sumBR+=base*k*(1.-b.props.w)*mix(fd,ss,b.color.w)/pi;
 sumBR+=mix(vec3(1.),tint,m.odd.w)*k*b.color.x*fifth(vh);
 sumBR+=vec3(.25*b.color.y*distBR(coat,h)*(.04+.96*fifth(vh))*smithBR(vec4(.25,.25,0.,0.),v,l,false)/(4.*nv*nl));
 }
 return vec4(sumBR*nl,prob);
}
